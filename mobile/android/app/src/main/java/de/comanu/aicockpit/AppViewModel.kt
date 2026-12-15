package de.comanu.aicockpit

import android.app.Application
import android.content.Intent
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import de.comanu.aicockpit.core.Board
import de.comanu.aicockpit.core.Computer
import de.comanu.aicockpit.core.DeviceKey
import de.comanu.aicockpit.core.Logic
import de.comanu.aicockpit.core.PairLink
import de.comanu.aicockpit.core.Push
import de.comanu.aicockpit.core.Relay
import de.comanu.aicockpit.core.RelayException
import de.comanu.aicockpit.core.Status
import de.comanu.aicockpit.core.SessionInfo
import de.comanu.aicockpit.core.Store
import de.comanu.aicockpit.core.TaskInfo
import kotlinx.serialization.json.JsonObject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Vier Bereiche unten. Neues gibt es über „+“ in der Kopfzeile. */
enum class Tab(val label: String) { NOW("Jetzt"), PROJECTS("Projekte"), TASKS("Aufgaben"), MORE("Mehr") }

/** Ziele innerhalb eines Bereichs (eigener Verlauf je Bereich, Zurück-Taste geht eins zurück). */
sealed interface Route {
    data class Session(val id: String) : Route
    data class ProjectPage(val id: String) : Route
    /** Ruhende und erledigte Sitzungen (null = alle Projekte) */
    data class Finished(val projectId: String?) : Route
    /** Erledigte Aufgaben (null = alle Projekte) */
    data class DoneTasks(val projectId: String?) : Route
}

/** Kurze Meldung unten am Bildschirm (Snackbar). */
data class Toast(val text: String, val error: Boolean = false)

/** Eingaben im Bereich „Neu“: Kanban-Aufgabe oder neue Sitzung. */
data class NewForm(
    val isTask: Boolean = true,
    val projectId: String = "",
    val title: String = "",
    val text: String = "",
    val start: Boolean = true,
)

/**
 * Zustand der App: gekoppelte Rechner, Stand des gewählten Rechners, Aufträge.
 * Fragt den Stand alle ~4 s ab, solange die App sichtbar ist ([pollWhileVisible]).
 */
class AppViewModel(app: Application) : AndroidViewModel(app) {
    private val store = Store(app)
    private val relay = Relay(app)

    var computers by mutableStateOf(store.computers)
        private set
    var current by mutableStateOf(computers.find { it.key == store.currentKey } ?: computers.firstOrNull())
        private set
    var status by mutableStateOf<Status?>(null)
        private set
    var statusError by mutableStateOf<String?>(null)
        private set
    var lastFetch by mutableStateOf(0L)
        private set
    var tab by mutableStateOf(Tab.NOW)
    var pairLink by mutableStateOf<PairLink?>(null)
    var form by mutableStateOf(NewForm())
    /** Blatt „Neu“ (Aufgabe/Sitzung) offen? */
    var showNew by mutableStateOf(false)
    /** Verlauf je Bereich */
    val paths = mutableStateMapOf<Tab, List<Route>>()
    /** Am Gerät ausgeblendete Sitzungen je Rechner (box → id → lastActivity) */
    var dismissedByBox by mutableStateOf(store.dismissed)
        private set
    var taskFilter by mutableStateOf(store.taskFilter)
        private set
    var busy by mutableStateOf(false)
        private set

    val drafts = mutableStateMapOf<String, String>()

    private val toastChannel = Channel<Toast>(Channel.BUFFERED)
    val toasts = toastChannel.receiveAsFlow()

    val pushConfigured get() = Push.isConfigured
    val defaultDeviceName: String = Build.MODEL?.takeIf { it.isNotBlank() } ?: "Android"

    init {
        // Schlüssel früh erzeugen (einmal je Installation), nicht erst beim Koppeln
        viewModelScope.launch(Dispatchers.Default) { runCatching { DeviceKey.get(app) } }
        Push.syncAsync(app)
    }

    fun toast(text: String, error: Boolean = false) {
        toastChannel.trySend(Toast(text, error))
    }

    // ---------- Stand ----------

    suspend fun pollWhileVisible() {
        while (true) {
            refresh()
            delay(4_000)
        }
    }

    suspend fun refresh() {
        val c = current ?: return
        try {
            val s = relay.status(c)
            if (current?.key != c.key) return
            status = s
            statusError = null
            lastFetch = System.currentTimeMillis()
            if (!c.confirmed) saveComputer(c.copy(confirmed = true))
            reportResults(s)
            pruneDismissed(s, c.box)
        } catch (e: RelayException) {
            if (current?.key != c.key) return
            statusError = when (e.status) {
                404 -> if (c.confirmed) "Kein Stand vom Rechner – wurde das Gerät dort entfernt?" else "Warte auf den Rechner … (AI-Cockpit muss laufen)"
                0, -1 -> e.message
                else -> "Relay: ${e.message}"
            }
        } catch (e: Exception) {
            // Unlesbarer Stand darf die App nicht beenden
            statusError = "Stand nicht lesbar: ${e.message ?: e.javaClass.simpleName}"
        }
    }

    /** Erledigte Aufträge aus der Warteliste nehmen und melden. */
    private fun reportResults(s: Status) {
        val c = current ?: return
        val done = s.results.associateBy { it.id }
        val pending = store.pending
        val still = pending.filter { p ->
            val r = done[p.id]
            if (p.box == c.box && r != null) {
                toast((if (r.ok) "✓ " else "✗ ") + r.text, !r.ok)
                false
            } else Logic.nowSeconds() - p.at < 7 * 86_400
        }
        if (still.size != pending.size) store.pending = still
    }

    val pendingForCurrent get() = store.pending.filter { it.box == current?.box }

    // ---------- Navigation ----------

    /** Stand samt Ausblendungen des gewählten Rechners (null, solange kein Stand da ist). */
    val board: Board? get() = status?.let { Board(it, dismissedByBox[current?.box].orEmpty()) }

    val path: List<Route> get() = paths[tab].orEmpty()

    fun open(route: Route) {
        if (tab == Tab.MORE) {
            tab = Tab.NOW
            paths[Tab.NOW] = listOf(route)
        } else {
            paths[tab] = path + route
        }
    }

    fun back() {
        if (path.isNotEmpty()) paths[tab] = path.dropLast(1)
    }

    /** Tippen auf den aktiven Bereich führt zu dessen Anfang zurück. */
    fun selectTab(t: Tab) {
        if (t == tab) paths[t] = emptyList() else tab = t
    }

    fun openNew(isTask: Boolean, projectId: String? = null) {
        form = form.copy(isTask = isTask, projectId = projectId ?: form.projectId)
        showNew = true
    }

    fun chooseTaskFilter(projectId: String) {
        taskFilter = projectId
        store.taskFilter = projectId
    }

    // ---------- Ausblenden („Erledigt“ nur am Gerät) ----------

    /** Sitzung aus der Übersicht nehmen, bis sich in ihr wieder etwas tut. Am Rechner ändert sich nichts. */
    fun dismiss(s: SessionInfo) {
        val box = current?.box ?: return
        if (s.status == "needs_input") return // Rückfragen nie ausblenden
        setDismissed(box, dismissedByBox[box].orEmpty() + (s.id to s.lastActivity))
    }

    fun restore(s: SessionInfo) {
        val box = current?.box ?: return
        setDismissed(box, dismissedByBox[box].orEmpty() - s.id)
    }

    /** Einträge zu Sitzungen, die es nicht mehr gibt, verwerfen (Speicher bleibt klein). */
    private fun pruneDismissed(s: Status, box: String) {
        val map = dismissedByBox[box] ?: return
        val ids = s.sessions.map { it.id }.toSet()
        val kept = map.filterKeys { it in ids }
        if (kept.size != map.size) setDismissed(box, kept)
    }

    private fun setDismissed(box: String, map: Map<String, Long>) {
        dismissedByBox = if (map.isEmpty()) dismissedByBox - box else dismissedByBox + (box to map)
        store.dismissed = dismissedByBox
    }

    // ---------- Rechner ----------

    private fun saveComputer(c: Computer) {
        store.update(c)
        computers = store.computers
        if (current?.key == c.key) current = c
    }

    fun select(c: Computer) {
        if (current?.key == c.key) return
        current = c
        store.currentKey = c.key
        status = null
        statusError = null
        paths.clear() // Ziele des anderen Rechners gelten hier nicht
        viewModelScope.launch { refresh() }
    }

    fun remove(c: Computer) {
        Push.unregisterAsync(getApplication(), c)
        store.computers = store.computers.filter { it.key != c.key }
        computers = store.computers
        store.pending = store.pending.filter { it.box != c.box }
        if (computers.none { it.box == c.box }) setDismissed(c.box, emptyMap())
        if (current?.key == c.key) {
            paths.clear()
            current = computers.firstOrNull()
            store.currentKey = current?.key
            status = null
            statusError = null
            viewModelScope.launch { refresh() }
        }
    }

    // ---------- Koppeln ----------

    /** Link aus App Link, QR-Code oder Zwischenablage. */
    fun offerPairLink(text: String?) {
        val link = text?.let { Logic.parsePairLink(it, BuildConfig.DEBUG) }
        if (link == null) toast("Kein gültiger Kopplungs-Link. Bitte den QR-Code im AI-Cockpit neu erzeugen.", true)
        else pairLink = link
    }

    fun pair(link: PairLink, deviceName: String) {
        if (busy) return
        busy = true
        viewModelScope.launch {
            try {
                val name = deviceName.trim().ifBlank { "Android" }.take(60)
                val c = Computer(link.relay, link.box, link.macPub, link.macName, name)
                withContext(Dispatchers.Default) { DeviceKey.get(getApplication()) }
                relay.send(c, Logic.order("pair", mapOf("token" to link.token, "name" to name)), "Kopplung", withPub = true)
                store.computers = listOf(c) + store.computers.filter { it.key != c.key }
                computers = store.computers
                current = c
                store.currentKey = c.key
                status = null
                statusError = null
                pairLink = null
                tab = Tab.NOW
                paths.clear()
                toast("Kopplung geschickt – der Rechner bestätigt gleich.")
                Push.syncAsync(getApplication())
                refresh()
            } catch (e: Exception) {
                toast("Koppeln fehlgeschlagen: ${e.message}", true)
            } finally {
                busy = false
            }
        }
    }

    // ---------- Aufträge ----------

    /** Auftrag verschlüsselt an den gewählten Rechner; erscheint bis zur Rückmeldung unter „Unterwegs“. */
    private fun sendOrder(order: JsonObject, label: String, onSent: () -> Unit = {}) {
        val c = current ?: return
        if (busy) return
        busy = true
        viewModelScope.launch {
            try {
                relay.send(c, order, label)
                onSent()
                toast("Verschlüsselt verschickt.")
            } catch (e: Exception) {
                toast("Senden fehlgeschlagen: ${e.message}", true)
            } finally {
                busy = false
            }
        }
    }

    fun sendReply(sessionId: String, label: String) {
        val text = drafts[sessionId]?.trim().orEmpty()
        if (text.isEmpty()) return
        sendOrder(Logic.order("send", mapOf("sessionId" to sessionId, "text" to text)), label) { drafts.remove(sessionId) }
    }

    /** Sitzung am Rechner archivieren. */
    fun archive(s: SessionInfo) = sendOrder(Logic.archiveOrder(s.id), "Archivieren: ${s.title}")

    /** Kanban-Aufgabe am Rechner als erledigt markieren. */
    fun markDone(t: TaskInfo) = sendOrder(Logic.taskDoneOrder(t.id), "Erledigt: ${t.title}")

    /** Rückfrage beantworten (Auswahl je Frage). */
    fun answer(s: SessionInfo, selection: List<Set<Int>>, onSent: () -> Unit = {}) {
        if (!Logic.answerComplete(s.questions, selection)) return
        sendOrder(Logic.answerOrder(s, selection), "Antwort: ${s.title}", onSent)
    }

    fun submitNew() {
        val c = current ?: return
        val f = form
        val title = f.title.trim()
        val text = f.text.trim()
        if (f.isTask && title.isEmpty()) return toast("Bitte einen Titel angeben.", true)
        if (!f.isTask && text.isEmpty()) return toast("Bitte eine Nachricht eingeben.", true)
        if (busy) return
        busy = true
        viewModelScope.launch {
            try {
                if (f.isTask) {
                    relay.send(c, Logic.order("task", mapOf("projectId" to f.projectId, "title" to title, "description" to text, "start" to f.start)), title)
                } else {
                    relay.send(c, Logic.order("session", mapOf("projectId" to f.projectId, "text" to text)), "Neue Sitzung")
                }
                form = f.copy(title = "", text = "")
                showNew = false
                toast("Verschlüsselt verschickt.")
            } catch (e: Exception) {
                toast("Senden fehlgeschlagen: ${e.message}", true)
            } finally {
                busy = false
            }
        }
    }

    // ---------- Aufruf von außen (App Link, Mitteilung) ----------

    fun handleIntent(intent: Intent?) {
        intent ?: return
        if (intent.action == Intent.ACTION_VIEW) {
            intent.dataString?.let { offerPairLink(it) }
            return
        }
        val box = intent.getStringExtra(Push.EXTRA_BOX) ?: return
        computers.find { it.box == box }?.let { select(it) }
        showNew = false
        tab = Tab.NOW
        paths[Tab.NOW] = intent.getStringExtra(Push.EXTRA_SESSION)?.let { listOf(Route.Session(it)) } ?: emptyList()
    }
}
