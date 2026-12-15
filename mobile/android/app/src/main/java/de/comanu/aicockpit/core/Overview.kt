package de.comanu.aicockpit.core

import java.text.Collator
import java.text.Normalizer
import java.util.Locale

// Ordnen für die Übersicht: Welche Sitzung braucht mich, welche ist erledigt, wie hängen Projekte zusammen.
// Reine Logik ohne Oberfläche (geprüft in LogicTest). Regeln: PROTOKOLL.md, „Ordnen in den Apps“.

/** Wohin eine Sitzung gehört (Reihenfolge = Wichtigkeit). */
enum class Bucket(val title: String) {
    QUESTION("Rückfrage"),
    REVIEW("Fertig – ansehen"),
    WORKING("Arbeitet"),
    IDLE("Ruht"),
    DONE("Erledigt");

    /** Zählt für „braucht dich“ (Abzeichen, oben in „Jetzt“). */
    val needsMe get() = this == QUESTION || this == REVIEW
}

object Overview {
    /** „Fertig“ ohne Reaktion länger als das gilt als ruhend. */
    const val IDLE_AFTER = 24 * 3600L

    /**
     * Einordnung einer Sitzung. [dismissedAt] = lastActivity beim Ausblenden am Gerät;
     * ändert sich lastActivity danach, ist die Sitzung wieder da.
     */
    fun bucket(s: SessionInfo, task: TaskInfo?, dismissedAt: Long?, now: Long): Bucket {
        if (s.status == "needs_input") return Bucket.QUESTION // Rückfragen nie verstecken
        if (s.status == "exited") return Bucket.DONE
        if (task != null && (task.state == "done" || task.merged)) return Bucket.DONE
        if (dismissedAt != null && dismissedAt >= s.lastActivity) return Bucket.DONE
        if (s.agent == "shell") return Bucket.IDLE
        return when (s.status) {
            "working", "starting" -> Bucket.WORKING
            "waiting" -> if (now - s.lastActivity > IDLE_AFTER) Bucket.IDLE else Bucket.REVIEW
            else -> Bucket.IDLE
        }
    }

    /** Letzter Teil des Pfads („Kunde A / Webshop“ → „Webshop“). */
    fun name(path: String): String = path.split(" / ").last()

    /** Ordner eines Projekts („Kunde A / Webshop“ → „Kunde A“, oberste Ebene → ""). */
    fun folder(path: String): String = path.split(" / ").dropLast(1).joinToString(" / ")

    private val collator: Collator = Collator.getInstance(Locale.GERMAN).apply { strength = Collator.SECONDARY }

    /** Projekte nach Ordnern gruppiert, Ordner und Projekte alphabetisch, oberste Ebene zuerst. */
    fun grouped(projects: List<Project>): List<Pair<String, List<Project>>> =
        projects.groupBy { folder(it.path) }.entries
            .sortedWith { a, b ->
                if (a.key.isEmpty() != b.key.isEmpty()) (if (a.key.isEmpty()) -1 else 1) else collator.compare(a.key, b.key)
            }
            .map { (k, list) -> k to list.sortedWith { x, y -> collator.compare(name(x.path), name(y.path)) } }

    private fun fold(text: String): String =
        Normalizer.normalize(text, Normalizer.Form.NFD).replace(Regex("\\p{M}+"), "").lowercase(Locale.ROOT)

    /** Suche: alle Wörter müssen vorkommen (Groß-/Kleinschreibung und Akzente egal). */
    fun matches(query: String, fields: List<String?>): Boolean {
        val words = query.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
        if (words.isEmpty()) return true
        val hay = fold(fields.filterNotNull().joinToString(" "))
        return words.all { hay.contains(fold(it)) }
    }

    /** Eine Zeile Inhalt für Listen: die Frage, sonst das Ende der Antwort ohne Markdown-Zeichen am Zeilenanfang. */
    fun preview(s: SessionInfo): String? {
        s.questions.firstOrNull()?.let { q -> return q.question.ifBlank { q.header ?: "" }.ifBlank { null } }
        val r = s.reply ?: return null
        val lines = r.lines().map { it.trim { c -> c in "-*#> \t" } }.filter { it.isNotEmpty() }
        return lines.takeLast(2).joinToString(" ").ifBlank { null }
    }
}

/** Stand plus Ausblendungen: alles, was die Ansichten zum Ordnen brauchen. */
class Board(val status: Status, val dismissed: Map<String, Long>, val now: Long = Logic.nowSeconds()) {
    /** Aufgaben ohne die im Kanban weggeräumten (`archived`). */
    val tasks: List<TaskInfo> = status.tasks.filter { !it.archived }

    fun task(s: SessionInfo): TaskInfo? = status.tasks.find { it.sessionId == s.id }

    fun bucket(s: SessionInfo): Bucket = Overview.bucket(s, task(s), dismissed[s.id], now)

    fun isDismissed(s: SessionInfo): Boolean = dismissed[s.id]?.let { it >= s.lastActivity } ?: false

    /** Ausblenden möglich? Nicht bei Rückfragen und nicht bei ohnehin Erledigtem. */
    fun canDismiss(s: SessionInfo): Boolean = !isDismissed(s) && bucket(s).let { it != Bucket.DONE && it != Bucket.QUESTION }

    fun session(id: String?): SessionInfo? = status.sessions.find { it.id == id }

    fun column(t: TaskInfo): String = Logic.taskColumn(t, status.sessions)

    /** Sitzungen nach Wichtigkeit, dann neueste zuerst. */
    fun sessions(projectId: String? = null, buckets: Set<Bucket> = Bucket.entries.toSet()): List<SessionInfo> =
        status.sessions
            .filter { projectId == null || it.projectId == projectId }
            .map { it to bucket(it) }
            .filter { it.second in buckets }
            .sortedWith(compareBy<Pair<SessionInfo, Bucket>> { it.second.ordinal }.thenByDescending { it.first.lastActivity })
            .map { it.first }

    /** Anzahl „braucht dich“ (Rückfrage + fertig). */
    val needsMeCount: Int get() = status.sessions.count { bucket(it).needsMe }

    fun counts(projectId: String): Map<Bucket, Int> =
        status.sessions.filter { it.projectId == projectId }.groupingBy { bucket(it) }.eachCount()

    fun openTasks(projectId: String? = null): List<TaskInfo> =
        tasks.filter { (projectId == null || it.projectId == projectId) && column(it) != "Erledigt" }

    fun doneTasks(projectId: String? = null): List<TaskInfo> =
        tasks.filter { (projectId == null || it.projectId == projectId) && column(it) == "Erledigt" }

    /** Offene Aufgaben nach Kanban-Spalte, innerhalb der Spalte in der Reihenfolge des Stands. */
    fun sortedByColumn(list: List<TaskInfo>): List<TaskInfo> =
        list.withIndex().sortedWith(compareBy({ Logic.taskColumns.indexOf(column(it.value)) }, { it.index })).map { it.value }

    /** Projekte mit laufender Arbeit oder offenen Aufgaben, zuletzt aktive zuerst. */
    val activeProjects: List<Project>
        get() {
            val last = mutableMapOf<String, Long>()
            for (s in status.sessions) {
                val pid = s.projectId ?: continue
                if (bucket(s) <= Bucket.WORKING) last[pid] = maxOf(last[pid] ?: 0, s.lastActivity)
            }
            for (t in openTasks()) {
                val pid = t.projectId ?: continue
                if (pid !in last) last[pid] = 0
            }
            return status.projects
                .filter { it.id in last }
                .sortedWith(compareByDescending<Project> { last[it.id] ?: 0 }.thenBy { it.path })
        }
}
