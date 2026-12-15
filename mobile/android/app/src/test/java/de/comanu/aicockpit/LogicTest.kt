package de.comanu.aicockpit

import de.comanu.aicockpit.core.Board
import de.comanu.aicockpit.core.Bucket
import de.comanu.aicockpit.core.Crypto
import de.comanu.aicockpit.core.Logic
import de.comanu.aicockpit.core.Overview
import de.comanu.aicockpit.core.Project
import de.comanu.aicockpit.core.Question
import de.comanu.aicockpit.core.QuestionOption
import de.comanu.aicockpit.core.SessionInfo
import de.comanu.aicockpit.core.Status
import de.comanu.aicockpit.core.TaskInfo
import de.comanu.aicockpit.core.lenientJson
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LogicTest {
    private val box = "jJNSesrxZCB8hCkiVvk3IHbCpfJTrGrxTKxPrsoW58g"
    private val macPub = Crypto.generateKeyPair().pubB64

    private fun payload(m: String = box, k: String = macPub, t: String = "einmal", n: String? = "Büro-Mac"): String {
        val name = if (n == null) "" else ""","n":"$n""""
        return Crypto.b64u("""{"m":"$m","k":"$k","t":"$t"$name}""".toByteArray())
    }

    @Test fun kopplungsLinkStandard() {
        val l = Logic.parsePairLink("https://relay.comanu.de/pair#pair=${payload()}")
        assertNotNull(l)
        assertEquals("https://relay.comanu.de", l!!.relay)
        assertEquals(box, l.box)
        assertEquals(macPub, l.macPub)
        assertEquals("einmal", l.token)
        assertEquals("Büro-Mac", l.macName)
    }

    @Test fun kopplungsLinkSelbstBetriebenUndWebApp() {
        assertEquals("https://relay.example.org/cockpit", Logic.parsePairLink("https://relay.example.org/cockpit/pair#pair=${payload()}")?.relay)
        assertEquals("https://relay.example.org", Logic.parsePairLink("https://relay.example.org/#pair=${payload()}")?.relay)
        assertEquals("Rechner", Logic.parsePairLink("https://relay.example.org/pair#pair=${payload(n = null)}")?.macName)
    }

    @Test fun kopplungsLinkUngueltig() {
        assertNull(Logic.parsePairLink("https://relay.comanu.de/pair"))
        assertNull(Logic.parsePairLink("https://relay.comanu.de/pair#pair=%%%"))
        assertNull(Logic.parsePairLink("https://relay.comanu.de/pair#pair=${payload(m = "kurz")}"))
        assertNull(Logic.parsePairLink("https://relay.comanu.de/pair#pair=${payload(k = "AAAA")}"))
        assertNull(Logic.parsePairLink("https://relay.comanu.de/pair#pair=${payload(t = "")}"))
        // http nur lokal und nur im Debug-Build
        assertNull(Logic.parsePairLink("http://relay.example.org/pair#pair=${payload()}", allowLocalHttp = true))
        assertNull(Logic.parsePairLink("http://10.0.2.2:8787/pair#pair=${payload()}"))
        assertEquals("http://10.0.2.2:8787", Logic.parsePairLink("http://10.0.2.2:8787/pair#pair=${payload()}", allowLocalHttp = true)?.relay)
        assertNull(Logic.parsePairLink("ftp://relay.example.org/pair#pair=${payload()}"))
    }

    @Test fun auftragHatPflichtfelder() {
        val o = Logic.order("task", mapOf("projectId" to "p1", "title" to "Login-Fehler beheben", "start" to true, "leer" to null), id = "a1", ts = 5)
        assertEquals("a1", o["id"]!!.jsonPrimitive.content)
        assertEquals("5", o["ts"]!!.jsonPrimitive.content)
        assertEquals("task", o["type"]!!.jsonPrimitive.content)
        assertEquals("true", o["start"]!!.jsonPrimitive.content)
        assertFalse(o.containsKey("leer"))
        assertEquals(20_000, Logic.order("send", mapOf("text" to "x".repeat(30_000)))["text"]!!.jsonPrimitive.content.length)
    }

    @Test fun standMitUnbekanntenFeldernUndWerten() {
        val s = lenientJson.decodeFromString(
            Status.serializer(),
            """{"ts":1765000000,"computer":"Büro","neu":{"x":1},
               "projects":[{"id":"p1","path":"Kunde A / Webshop","farbe":"rot"}],
               "sessions":[{"id":"s1","projectId":"p1","title":"Sitzung 1","agent":"claude","status":"träumt","lastActivity":1,"reply":null,
                            "questions":[{"question":"Welche Variante?","options":[{"label":"A"}]}]}],
               "tasks":[{"id":"t1","projectId":"p1","title":"T","state":"archiviert","sessionId":null}],
               "results":[{"id":"a1","ok":true,"text":"Erledigt","at":1}],
               "push":{"enabled":false,"allowed":false}}""",
        )
        assertEquals("träumt", Logic.statusLabel(s.sessions[0]))
        assertEquals("Kunde A / Webshop", Logic.projectPath(s, "p1"))
        assertEquals("(Projekt gelöscht)", Logic.projectPath(s, "p9"))
        assertEquals(false, s.push?.allowed)
        assertEquals("Prüfen", Logic.taskColumn(s.tasks[0], s.sessions))
        // Minimaler Stand ohne Listen
        val leer = lenientJson.decodeFromString(Status.serializer(), """{"ts":1}""")
        assertTrue(leer.sessions.isEmpty())
        assertNull(leer.push)
    }

    @Test fun sitzungenSortiertUndSendbar() {
        val list = listOf(
            SessionInfo(id = "a", status = "exited", agent = "claude", lastActivity = 9),
            SessionInfo(id = "b", status = "working", agent = "claude", lastActivity = 5),
            SessionInfo(id = "c", status = "needs_input", agent = "claude", lastActivity = 1),
            SessionInfo(id = "d", status = "working", agent = "claude", lastActivity = 7),
            SessionInfo(id = "e", status = "unbekannt", agent = "shell", lastActivity = 7),
        )
        assertEquals(listOf("c", "d", "b", "a", "e"), Logic.sortSessions(list).map { it.id })
        assertFalse(Logic.canSend(list[0]))
        assertTrue(Logic.canSend(list[1]))
        assertFalse(Logic.canSend(list[2]))
        assertFalse(Logic.canSend(list[4]))
        assertEquals("Terminal", Logic.statusLabel(list[4]))
    }

    @Test fun aufgabenSpalten() {
        val sessions = listOf(SessionInfo(id = "s1", status = "needs_input"), SessionInfo(id = "s2", status = "waiting"))
        assertEquals("Erledigt", Logic.taskColumn(TaskInfo(state = "done"), sessions))
        assertEquals("Erledigt", Logic.taskColumn(TaskInfo(state = "started", merged = true), sessions))
        assertEquals("Offen", Logic.taskColumn(TaskInfo(state = "open"), sessions))
        assertEquals("Rückfrage", Logic.taskColumn(TaskInfo(state = "started", sessionId = "s1"), sessions))
        assertEquals("Prüfen", Logic.taskColumn(TaskInfo(state = "started", sessionId = "s2"), sessions))
        assertEquals("In Arbeit", Logic.taskColumn(TaskInfo(state = "started", sessionId = "s3"), sessions + SessionInfo(id = "s3", status = "working")))
        // Gestartet, aber Sitzung weg → Prüfen (nicht In Arbeit)
        assertEquals("Prüfen", Logic.taskColumn(TaskInfo(state = "started", sessionId = "weg"), sessions))
        assertEquals("Prüfen", Logic.taskColumn(TaskInfo(state = "started"), sessions))
    }

    @Test fun antwortGekuerztUndZeit() {
        val long = "Anfang " + "wort ".repeat(100) + "Ende."
        val short = Logic.shortReply(long)
        assertTrue(short.startsWith("… "))
        assertTrue(short.endsWith("Ende."))
        assertEquals("kurz", Logic.shortReply("kurz"))
        assertEquals("gerade eben", Logic.ago(100, now = 130))
        assertEquals("vor 5 min", Logic.ago(0, now = 300))
        assertEquals("vor 2 h", Logic.ago(0, now = 7200))
    }

    // ---------- Ordnen (PROTOKOLL.md, „Ordnen in den Apps“) ----------

    private val now = 1_000_000L
    private fun sess(id: String, status: String, agent: String = "claude", last: Long = now - 60, project: String = "p1") =
        SessionInfo(id = id, projectId = project, title = "Sitzung $id", agent = agent, status = status, lastActivity = last)

    @Test fun einordnungNachRegeln() {
        fun b(s: SessionInfo, task: TaskInfo? = null, d: Long? = null) = Overview.bucket(s, task, d, now)
        assertEquals(Bucket.QUESTION, b(sess("a", "needs_input")))
        // Rückfrage nie ausgeblendet, auch wenn ausgeblendet oder Aufgabe erledigt
        assertEquals(Bucket.QUESTION, b(sess("a", "needs_input"), TaskInfo(state = "done"), d = now))
        assertEquals(Bucket.DONE, b(sess("a", "exited")))
        assertEquals(Bucket.DONE, b(sess("a", "waiting"), TaskInfo(state = "done")))
        assertEquals(Bucket.DONE, b(sess("a", "working"), TaskInfo(state = "started", merged = true)))
        assertEquals(Bucket.IDLE, b(sess("a", "waiting", agent = "shell")))
        assertEquals(Bucket.IDLE, b(sess("a", "waiting", last = now - 25 * 3600)))
        assertEquals(Bucket.IDLE, b(sess("a", "träumt")))
        assertEquals(Bucket.REVIEW, b(sess("a", "waiting", last = now - 23 * 3600)))
        assertEquals(Bucket.WORKING, b(sess("a", "working")))
        assertEquals(Bucket.WORKING, b(sess("a", "starting")))
        assertEquals(Bucket.REVIEW, b(sess("a", "waiting"), TaskInfo(state = "started")))
    }

    @Test fun ausblendenUndWiederkommen() {
        val s = sess("a", "waiting", last = now - 100)
        // Ausgeblendet bei gleicher lastActivity → erledigt
        assertEquals(Bucket.DONE, Overview.bucket(s, null, now - 100, now))
        // Neue Aktivität danach → wieder da
        assertEquals(Bucket.REVIEW, Overview.bucket(s.copy(lastActivity = now - 10), null, now - 100, now))
        val board = Board(Status(sessions = listOf(s, sess("q", "needs_input"))), mapOf("a" to now - 100, "q" to now), now)
        assertTrue(board.isDismissed(s))
        assertFalse(board.canDismiss(s))
        assertFalse(board.canDismiss(board.session("q")!!)) // Rückfragen nie ausblendbar
        assertEquals(1, board.needsMeCount) // nur die Rückfrage
        assertTrue(Board(Status(sessions = listOf(sess("w", "working"))), emptyMap(), now).canDismiss(sess("w", "working")))
    }

    @Test fun boardSortiertZaehltUndBlendetArchivierteAus() {
        val st = Status(
            projects = listOf(Project("p1", "Kunde A / Webshop"), Project("p2", "Kunde A / App"), Project("p3", "Verein")),
            sessions = listOf(
                sess("w1", "working", last = now - 50),
                sess("w2", "working", last = now - 10),
                sess("r", "waiting", project = "p2"),
                sess("q", "needs_input", last = now - 5000),
                sess("x", "exited"),
            ),
            tasks = listOf(
                TaskInfo(id = "t1", projectId = "p3", state = "open"),
                TaskInfo(id = "t2", projectId = "p1", state = "done", archived = true),
                TaskInfo(id = "t3", projectId = "p1", state = "done"),
            ),
        )
        val board = Board(st, emptyMap(), now)
        assertEquals(listOf("q", "r", "w2", "w1", "x"), board.sessions().map { it.id })
        assertEquals(listOf("w2", "w1"), board.sessions("p1", setOf(Bucket.WORKING)).map { it.id })
        assertEquals(2, board.needsMeCount)
        assertEquals(mapOf(Bucket.QUESTION to 1, Bucket.WORKING to 2, Bucket.DONE to 1), board.counts("p1"))
        // Archivierte Aufgaben gar nicht zeigen
        assertEquals(listOf("t1", "t3"), board.tasks.map { it.id })
        assertEquals(listOf("t3"), board.doneTasks("p1").map { it.id })
        assertEquals(listOf("t1"), board.openTasks().map { it.id })
        // Aktiv: zuletzt aktive zuerst, offene Aufgabe zählt auch
        assertEquals(listOf("p1", "p2", "p3"), board.activeProjects.map { it.id })
        val archiviert = lenientJson.decodeFromString(Status.serializer(), """{"tasks":[{"id":"t","state":"done","archived":true}]}""")
        assertTrue(archiviert.tasks[0].archived)
        assertTrue(Board(archiviert, emptyMap()).tasks.isEmpty())
    }

    @Test fun projekteGruppiert() {
        assertEquals("Webshop", Overview.name("Kunde A / Webshop"))
        assertEquals("Kunde A", Overview.folder("Kunde A / Webshop"))
        assertEquals("Kunde A / Shops", Overview.folder("Kunde A / Shops / Webshop"))
        assertEquals("", Overview.folder("Privat"))
        val g = Overview.grouped(
            listOf(Project("1", "Kunde B / Webshop"), Project("2", "Privat"), Project("3", "Kunde A / Webshop"),
                Project("4", "Kunde A / App"), Project("5", "Ärzte / Praxis"), Project("6", "Archiv")),
        )
        assertEquals(listOf("", "Ärzte", "Kunde A", "Kunde B"), g.map { it.first })
        assertEquals(listOf("Archiv", "Privat"), g[0].second.map { it.path })
        assertEquals(listOf("4", "3"), g[2].second.map { it.id })
    }

    @Test fun sucheOhneGrossKleinUndAkzente() {
        assertTrue(Overview.matches("", listOf("egal")))
        assertTrue(Overview.matches("  ", listOf("egal")))
        assertTrue(Overview.matches("webshop", listOf("Kunde A / Webshop")))
        assertTrue(Overview.matches("CAFE kunde", listOf("Café", "Kunde A")))
        assertTrue(Overview.matches("ärger", listOf("Aerger", "Ärger im Shop")))
        assertTrue(Overview.matches("arger", listOf("Ärger")))
        assertFalse(Overview.matches("webshop app", listOf("Kunde A / Webshop")))
        assertTrue(Overview.matches("shop", listOf(null, "Webshop")))
    }

    @Test fun vorschauZeile() {
        val q = SessionInfo(questions = listOf(Question(question = "Welche Variante?", header = "Variante")), reply = "x")
        assertEquals("Welche Variante?", Overview.preview(q))
        assertEquals("Fertig. Tests grün", Overview.preview(SessionInfo(reply = "# Ergebnis\n\n- Fertig.\n> Tests grün\n")))
        assertNull(Overview.preview(SessionInfo()))
    }

    // ---------- Neue Aufträge ----------

    private val fragen = listOf(
        Question(question = "Welche Datenbank?", options = listOf(QuestionOption("SQLite"), QuestionOption("Postgres"))),
        Question(question = "Was testen?", multiSelect = true, options = listOf(QuestionOption("Login"), QuestionOption("Kasse"), QuestionOption("Suche"))),
    )

    @Test fun auftragArchivUndErledigt() {
        assertEquals(
            """{"id":"a1","ts":5,"type":"archive","sessionId":"s1"}""",
            Logic.archiveOrder("s1", id = "a1", ts = 5).toString(),
        )
        assertEquals(
            """{"id":"a2","ts":6,"type":"taskDone","taskId":"t1"}""",
            Logic.taskDoneOrder("t1", id = "a2", ts = 6).toString(),
        )
    }

    @Test fun auftragAntwort() {
        val s = SessionInfo(id = "s1", status = "needs_input", questions = fragen)
        val o = Logic.answerOrder(s, listOf(setOf(1), setOf(2, 0)), id = "a3", ts = 7)
        assertEquals(
            """{"id":"a3","ts":7,"type":"answer","sessionId":"s1","questions":["Welche Datenbank?","Was testen?"],"answers":[[1],[0,2]]}""",
            o.toString(),
        )
    }

    @Test fun antwortVollstaendig() {
        assertTrue(Logic.canAnswer(SessionInfo(status = "needs_input", questions = fragen)))
        assertFalse(Logic.canAnswer(SessionInfo(status = "needs_input"))) // z. B. Erlaubnisfrage
        assertFalse(Logic.canAnswer(SessionInfo(status = "needs_input", questions = listOf(Question(question = "Freitext?")))))
        assertFalse(Logic.canAnswer(SessionInfo(status = "waiting", questions = fragen)))

        assertFalse(Logic.answerComplete(fragen, listOf(setOf(0), emptySet())))
        assertFalse(Logic.answerComplete(fragen, listOf(setOf(0, 1), setOf(1)))) // Einfachauswahl: genau eine
        assertFalse(Logic.answerComplete(fragen, listOf(setOf(5), setOf(1)))) // ungültiger Index
        assertFalse(Logic.answerComplete(fragen, listOf(setOf(0))))
        assertTrue(Logic.answerComplete(fragen, listOf(setOf(0), setOf(1, 2))))

        var sel = List(2) { emptySet<Int>() }
        sel = Logic.toggleAnswer(fragen, sel, 0, 0)
        sel = Logic.toggleAnswer(fragen, sel, 0, 1) // ersetzt
        sel = Logic.toggleAnswer(fragen, sel, 1, 0)
        sel = Logic.toggleAnswer(fragen, sel, 1, 2)
        sel = Logic.toggleAnswer(fragen, sel, 1, 0) // schaltet ab
        assertEquals(listOf(setOf(1), setOf(2)), sel)
    }
}
