package de.comanu.aicockpit.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Send
import androidx.compose.material.icons.outlined.Archive
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Inventory2
import androidx.compose.material.icons.outlined.TaskAlt
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import de.comanu.aicockpit.AppViewModel
import de.comanu.aicockpit.Route
import de.comanu.aicockpit.core.Board
import de.comanu.aicockpit.core.Bucket
import de.comanu.aicockpit.core.Logic
import de.comanu.aicockpit.core.Overview
import de.comanu.aicockpit.core.Question
import de.comanu.aicockpit.core.SessionInfo
import de.comanu.aicockpit.core.TaskInfo

// ---------- Jetzt ----------

/** „Jetzt“: nur, was gerade zählt – Rückfragen, fertige Sitzungen, laufende. Ruhendes und Erledigtes dahinter. */
@Composable
internal fun NowScreen(vm: AppViewModel) {
    var query by rememberSaveable { mutableStateOf("") }
    val board = vm.board
    LazyColumn(contentPadding = listPadding) {
        item(key = "search") { SearchField(query, { query = it }, "Sitzung oder Projekt suchen") }
        if (statusPlaceholder(vm) || board == null) return@LazyColumn
        pendingSection(vm)
        if (query.isBlank()) {
            val active = board.sessions(buckets = setOf(Bucket.QUESTION, Bucket.REVIEW, Bucket.WORKING))
            val restCount = board.sessions(buckets = setOf(Bucket.IDLE, Bucket.DONE)).size
            if (active.isEmpty()) item(key = "empty") { Empty("Nichts zu tun. Über „+“ oben startest du eine Aufgabe oder Sitzung.") }
            for (b in listOf(Bucket.QUESTION, Bucket.REVIEW, Bucket.WORKING)) {
                val list = active.filter { board.bucket(it) == b }
                if (list.isEmpty()) continue
                item(key = "h-$b") { SectionTitle("${b.title} (${list.size})", bucketColor(b)) }
                items(list, key = { "s-" + it.id }) { SessionRow(vm, board, it) }
                if (b == Bucket.REVIEW) item(key = "hint-$b") { Hint("Lange drücken: als erledigt ausblenden.", Modifier.padding(bottom = 4.dp)) }
            }
            if (restCount > 0) item(key = "rest") {
                Spacer(Modifier.size(10.dp))
                LinkRow(Icons.Outlined.Inventory2, "Erledigt & ruhend", restCount) { vm.open(Route.Finished(null)) }
            }
        } else {
            // Suche über alle Sitzungen (auch erledigte) und Projekte
            val st = board.status
            val projects = st.projects.filter { Overview.matches(query, listOf(it.path)) }.take(20)
            val sessions = board.sessions().filter {
                Overview.matches(query, listOf(it.title, Logic.projectPath(st, it.projectId), it.reply))
            }.take(50)
            if (projects.isNotEmpty()) {
                item(key = "hp") { SectionTitle("Projekte") }
                items(projects, key = { "p-" + it.id }) { ProjectRow(vm, board, it, showsFolder = true) }
            }
            if (sessions.isNotEmpty()) {
                item(key = "hs") { SectionTitle("Sitzungen") }
                items(sessions, key = { "s-" + it.id }) { SessionRow(vm, board, it, showsBucket = true) }
            }
            if (projects.isEmpty() && sessions.isEmpty()) item(key = "none") { Empty("Nichts gefunden.") }
        }
    }
}

/** Ruhende und erledigte Sitzungen, optional nur eines Projekts. */
@Composable
internal fun FinishedScreen(vm: AppViewModel, projectId: String?) {
    val board = vm.board
    LazyColumn(contentPadding = listPadding) {
        if (statusPlaceholder(vm) || board == null) return@LazyColumn
        val idle = board.sessions(projectId, setOf(Bucket.IDLE))
        val done = board.sessions(projectId, setOf(Bucket.DONE))
        if (idle.isEmpty() && done.isEmpty()) item { Empty("Keine.") }
        if (idle.isNotEmpty()) {
            item(key = "hi") { SectionTitle("Ruht (${idle.size})", bucketColor(Bucket.IDLE)) }
            items(idle, key = { "s-" + it.id }) { SessionRow(vm, board, it, showsProject = projectId == null) }
            item(key = "fi") { Hint("Fertig, aber seit über einem Tag unverändert, und Terminals.") }
        }
        if (done.isNotEmpty()) {
            item(key = "hd") { SectionTitle("Erledigt (${done.size})", bucketColor(Bucket.DONE)) }
            items(done, key = { "s-" + it.id }) { SessionRow(vm, board, it, showsProject = projectId == null) }
            item(key = "fd") {
                Hint("Beendet, Aufgabe erledigt oder hier ausgeblendet. Ausgeblendete kommen zurück, sobald sich in der Sitzung etwas tut. Lange drücken: wieder einblenden.")
            }
        }
    }
}

/** Kompakte Zeile: Titel, Kurzzeit, Projekt und eine Zeile Inhalt. Tippen öffnet die Sitzung, lange drücken blendet aus/ein. */
@Composable
internal fun SessionRow(
    vm: AppViewModel,
    board: Board,
    s: SessionInfo,
    showsProject: Boolean = true,
    showsBucket: Boolean = false,
) {
    val bucket = board.bucket(s)
    var menu by remember { mutableStateOf(false) }
    val dismissed = board.isDismissed(s)
    val canMenu = dismissed || board.canDismiss(s)
    Box {
        CockpitCard(
            onClick = { vm.open(Route.Session(s.id)) },
            onLongClick = if (canMenu) ({ menu = true }) else null,
            compact = true,
        ) {
            Row(verticalAlignment = Alignment.Top) {
                Box(Modifier.padding(top = 6.dp).size(9.dp).clip(CircleShape).background(bucketColor(bucket)))
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            s.title.ifBlank { "Sitzung" }, Modifier.weight(1f),
                            fontWeight = FontWeight.Medium, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(Logic.shortAgo(s.lastActivity), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    val sub = listOfNotNull(
                        if (showsProject) Logic.projectPath(board.status, s.projectId) else null,
                        if (showsBucket) Logic.statusLabel(s) else null,
                    ).joinToString(" · ")
                    if (sub.isNotEmpty()) {
                        Text(sub, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Overview.preview(s)?.let {
                        Text(
                            it, fontSize = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis,
                            color = if (bucket == Bucket.QUESTION) LocalStateColors.current.orange else MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(top = 2.dp),
                        )
                    }
                }
            }
        }
        DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
            if (dismissed) {
                DropdownMenuItem(
                    text = { Text("Einblenden") }, leadingIcon = { Icon(Icons.Outlined.Visibility, null) },
                    onClick = { vm.restore(s); menu = false },
                )
            } else {
                DropdownMenuItem(
                    text = { Text("Erledigt (hier ausblenden)") }, leadingIcon = { Icon(Icons.Outlined.VisibilityOff, null) },
                    onClick = { vm.dismiss(s); menu = false },
                )
            }
        }
    }
}

// ---------- Sitzung im Ganzen ----------

/** Eine Sitzung: Titel, Status, Projekt, Aufgabe, Rückfragen, ganze letzte Antwort, Antwortfeld unten. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SessionDetailScreen(vm: AppViewModel, sessionId: String) {
    val board = vm.board
    if (board == null) {
        LazyColumn(contentPadding = listPadding) { statusPlaceholder(vm) }
        return
    }
    val s = board.session(sessionId)
    if (s == null) {
        Column(Modifier.padding(listPadding)) { Empty("Sitzung nicht mehr da – sie wurde am Rechner geschlossen oder archiviert.") }
        return
    }
    val task = board.task(s)
    val taskOpen = task != null && !task.archived && board.column(task) != "Erledigt"
    var confirmArchive by remember { mutableStateOf(false) }
    var confirmTask by remember { mutableStateOf<TaskInfo?>(null) }

    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(listPadding)) {
            Text(s.title.ifBlank { "Sitzung" }, fontWeight = FontWeight.SemiBold, fontSize = 20.sp)
            Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                StatusChip(s)
                Spacer(Modifier.width(8.dp))
                Hint(Logic.ago(s.lastActivity))
            }
            val project = board.status.projects.find { it.id == s.projectId }
            Row(
                Modifier.padding(top = 8.dp).clip(RoundedCornerShape(8.dp))
                    .clickable(enabled = project != null) { project?.let { vm.open(Route.ProjectPage(it.id)) } }
                    .padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(Icons.Outlined.Folder, null, Modifier.size(18.dp), tint = if (project != null) linkColor() else MaterialTheme.colorScheme.onSurfaceVariant)
                Spacer(Modifier.width(6.dp))
                Text(Logic.projectPath(board.status, s.projectId), fontSize = 14.sp, color = if (project != null) linkColor() else MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (task != null) Hint("Aufgabe: ${task.title} · ${board.column(task)}", Modifier.padding(top = 2.dp))

            // Aktionen
            FlowRow(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (board.isDismissed(s)) {
                    ActionButton(Icons.Outlined.Visibility, "Einblenden") { vm.restore(s) }
                } else if (board.canDismiss(s)) {
                    ActionButton(Icons.Outlined.VisibilityOff, "Erledigt") { vm.dismiss(s) }
                }
                if (taskOpen) ActionButton(Icons.Outlined.TaskAlt, "Aufgabe erledigt") { confirmTask = task }
                if (s.status != "exited") ActionButton(Icons.Outlined.Archive, "Archivieren") { confirmArchive = true }
            }

            // Rückfragen
            if (s.status == "needs_input") {
                if (Logic.canAnswer(s)) {
                    AnswerCard(vm, s)
                } else {
                    s.questions.forEach { QuestionReadOnly(it) }
                    Hint("Bitte am Rechner beantworten (z. B. Erlaubnis oder Freitext).", Modifier.padding(top = 10.dp))
                }
            }

            val reply = s.reply?.takeIf { it.isNotBlank() }
            if (reply != null) {
                Text(
                    "LETZTE ANTWORT", Modifier.padding(top = 16.dp, bottom = 6.dp),
                    fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                SelectionContainer {
                    Text(
                        reply, fontSize = 14.sp,
                        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp))
                            .background(MaterialTheme.colorScheme.onSurface.copy(alpha = 0.05f)).padding(12.dp),
                    )
                }
            } else if (s.questions.isEmpty()) {
                Hint(if (s.agent == "shell") "Terminal – Inhalt nur am Rechner." else "Noch keine Antwort.", Modifier.padding(top = 16.dp))
            }
        }
        if (Logic.canSend(s)) SendBar(vm, s)
    }

    if (confirmArchive) {
        AlertDialog(
            onDismissRequest = { confirmArchive = false },
            title = { Text("Archivieren?") },
            text = { Text("Sitzung am Rechner archivieren? Der Prozess endet, das Gespräch bleibt im Archiv des Cockpits.") },
            confirmButton = { TextButton(colors = textButtonColors(), onClick = { vm.archive(s); confirmArchive = false }) { Text("Archivieren") } },
            dismissButton = { TextButton(colors = textButtonColors(), onClick = { confirmArchive = false }) { Text("Abbrechen") } },
        )
    }
    confirmTask?.let { t -> ConfirmTaskDone(vm, t) { confirmTask = null } }
}

@Composable
private fun ActionButton(icon: ImageVector, text: String, onClick: () -> Unit) {
    OutlinedButton(colors = outlinedButtonColors(), onClick = onClick) {
        Icon(icon, null, Modifier.size(18.dp))
        Spacer(Modifier.width(6.dp))
        Text(text)
    }
}

@Composable
private fun SendBar(vm: AppViewModel, s: SessionInfo) {
    Row(
        Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceContainer).padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        OutlinedTextField(
            value = vm.drafts[s.id] ?: "",
            onValueChange = { vm.drafts[s.id] = it.take(20_000) },
            modifier = Modifier.weight(1f).heightIn(min = 52.dp, max = 180.dp),
            placeholder = { Text(if (s.status == "waiting") "Antwort an Claude …" else "Nachricht (wartet, bis Claude fertig ist) …", fontSize = 14.sp) },
            shape = RoundedCornerShape(10.dp),
            textStyle = MaterialTheme.typography.bodyMedium,
        )
        Spacer(Modifier.width(8.dp))
        FilledIconButton(
            onClick = { vm.sendReply(s.id, s.title) },
            enabled = !vm.busy && !vm.drafts[s.id].isNullOrBlank(),
            colors = IconButtonDefaults.filledIconButtonColors(containerColor = Accent, contentColor = OnAccent),
            modifier = Modifier.size(48.dp),
        ) { Icon(Icons.AutoMirrored.Outlined.Send, contentDescription = "Senden") }
    }
}

/** Rückfrage mit antippbaren Optionen: Einfachauswahl genau eine, Mehrfachauswahl beliebig viele (mind. eine). */
@Composable
private fun AnswerCard(vm: AppViewModel, s: SessionInfo) {
    // Neue Fragen (anderer Text) setzen die Auswahl zurück
    var selection by remember(s.id, s.questions) { mutableStateOf(List(s.questions.size) { emptySet<Int>() }) }
    var sent by remember(s.id, s.questions) { mutableStateOf(false) }
    val orange = LocalStateColors.current.orange
    Column(
        Modifier.padding(top = 14.dp).fillMaxWidth().clip(RoundedCornerShape(12.dp))
            .background(orange.copy(alpha = 0.1f)).padding(12.dp),
    ) {
        s.questions.forEachIndexed { qi, q ->
            if (qi > 0) Spacer(Modifier.size(12.dp))
            q.header?.takeIf { it.isNotBlank() }?.let { Text(it.uppercase(), fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = orange) }
            Text(q.question, fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
            if (q.multiSelect) Hint("Mehrere möglich")
            q.options.forEachIndexed { oi, o ->
                val checked = oi in selection.getOrElse(qi) { emptySet() }
                val toggle = { selection = Logic.toggleAnswer(s.questions, selection, qi, oi) }
                val rowMod = if (q.multiSelect) {
                    Modifier.toggleable(value = checked, role = Role.Checkbox, onValueChange = { toggle() })
                } else {
                    Modifier.selectable(selected = checked, role = Role.RadioButton, onClick = toggle)
                }
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).then(rowMod).padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (q.multiSelect) Checkbox(checked = checked, onCheckedChange = null, modifier = Modifier.padding(8.dp))
                    else RadioButton(selected = checked, onClick = null, modifier = Modifier.padding(8.dp))
                    Column(Modifier.weight(1f)) {
                        Text(o.label, fontSize = 14.sp)
                        o.description?.takeIf { it.isNotBlank() }?.let { Hint(it) }
                    }
                }
            }
        }
        Button(
            onClick = { vm.answer(s, selection) { sent = true } },
            enabled = !vm.busy && Logic.answerComplete(s.questions, selection),
            modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
        ) {
            Icon(Icons.Outlined.CheckCircle, null, Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
            Text("Antwort senden", fontWeight = FontWeight.SemiBold)
        }
        if (sent) Hint("Verschickt – der Rechner gibt die Antwort ein.", Modifier.padding(top = 6.dp))
        Hint("Freitext und Erlaubnisfragen bitte am Rechner.", Modifier.padding(top = 6.dp))
    }
}

/** Rückfrage nur zum Lesen (z. B. Freitextfrage ohne Optionen). */
@Composable
private fun QuestionReadOnly(q: Question) {
    Column(Modifier.padding(top = 12.dp)) {
        q.header?.takeIf { it.isNotBlank() }?.let { Text(it, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        Text(q.question, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
        q.options.forEach { o ->
            Text(
                "• " + o.label + (o.description?.takeIf { it.isNotBlank() }?.let { " – $it" } ?: ""),
                fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = 6.dp, top = 2.dp),
            )
        }
    }
}
