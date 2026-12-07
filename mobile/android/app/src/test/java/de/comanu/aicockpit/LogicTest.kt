package de.comanu.aicockpit

import de.comanu.aicockpit.core.Crypto
import de.comanu.aicockpit.core.Logic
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
        assertEquals("In Arbeit", Logic.taskColumn(s.tasks[0], s.sessions))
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
}
