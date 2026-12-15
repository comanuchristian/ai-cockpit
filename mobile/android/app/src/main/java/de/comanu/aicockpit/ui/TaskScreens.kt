@file:OptIn(ExperimentalMaterial3Api::class)

package de.comanu.aicockpit.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.TaskAlt
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import de.comanu.aicockpit.AppViewModel
import de.comanu.aicockpit.Route
import de.comanu.aicockpit.core.Board
import de.comanu.aicockpit.core.Logic
import de.comanu.aicockpit.core.Status
import de.comanu.aicockpit.core.TaskInfo

@Composable
private fun columnColor(col: String): Color {
    val c = LocalStateColors.current
    return when (col) {
        "Rückfrage" -> c.orange
        "Prüfen" -> c.green
        "In Arbeit" -> c.blue
        else -> c.muted
    }
}

/** Kanban-Aufgaben, gruppiert wie die Spalten am Rechner. Erledigte stehen hinter einer eigenen Zeile. */
@Composable
internal fun TasksScreen(vm: AppViewModel) {
    val board = vm.board
    LazyColumn(contentPadding = listPadding) {
        if (statusPlaceholder(vm) || board == null) return@LazyColumn
        val st = board.status
        val pid = vm.taskFilter.takeIf { f -> f.isNotEmpty() && st.projects.any { it.id == f } }
        val open = board.openTasks(pid)
        val done = board.doneTasks(pid).size
        item(key = "filter") { ProjectFilter(vm, board, pid) }
        pendingSection(vm)
        if (open.isEmpty()) item(key = "empty") { Empty(if (done > 0) "Alle Aufgaben erledigt." else "Noch keine Aufgaben. Über „+“ oben legst du eine an.") }
        for (col in Logic.taskColumns.filter { it != "Erledigt" }) {
            val list = open.filter { board.column(it) == col }
            if (list.isEmpty()) continue
            item(key = "h-$col") { SectionTitle("$col (${list.size})", columnColor(col)) }
            items(list, key = { "t-" + it.id }) { TaskRow(vm, board, it, showsProject = pid == null) }
        }
        if (done > 0) item(key = "done") {
            LinkRow(Icons.Outlined.CheckCircle, "Erledigt", done) { vm.open(Route.DoneTasks(pid)) }
        }
    }
}

/** Projektfilter: zur Wahl stehen Projekte mit Aufgaben (und das gewählte). Bleibt beim nächsten Start erhalten. */
@Composable
private fun ProjectFilter(vm: AppViewModel, board: Board, selected: String?) {
    var expanded by remember { mutableStateOf(false) }
    val withTasks = board.tasks.mapNotNull { it.projectId }.toSet()
    val projects = board.status.projects.filter { it.id in withTasks || it.id == selected }
    ExposedDropdownMenuBox(expanded = expanded, onExpandedChange = { expanded = it }, modifier = Modifier.padding(bottom = 4.dp)) {
        OutlinedTextField(
            value = if (selected == null) "Alle Projekte" else Logic.projectPath(board.status, selected),
            onValueChange = {}, readOnly = true, singleLine = true,
            label = { Text("Projekt") },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded) },
            modifier = Modifier.fillMaxWidth().menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable),
        )
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }, modifier = Modifier.exposedDropdownSize()) {
            DropdownMenuItem(text = { Text("Alle Projekte") }, onClick = { vm.chooseTaskFilter(""); expanded = false })
            projects.forEach { p ->
                DropdownMenuItem(text = { Text(p.path) }, onClick = { vm.chooseTaskFilter(p.id); expanded = false })
            }
        }
    }
}

/** Aufgabenzeile; mit Sitzung führt sie dorthin. Offene Aufgaben lassen sich als erledigt markieren. */
@Composable
internal fun TaskRow(vm: AppViewModel, board: Board, t: TaskInfo, showsProject: Boolean = true) {
    val col = board.column(t)
    val session = board.session(t.sessionId)
    var confirm by remember { mutableStateOf(false) }
    CockpitCard(onClick = session?.let { s -> { vm.open(Route.Session(s.id)) } }, compact = true) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(t.title.ifBlank { "Aufgabe" }, fontSize = 15.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                val sub = listOfNotNull(
                    if (showsProject) Logic.projectPath(board.status, t.projectId) else null,
                    if (col == "Prüfen" && session == null && t.state == "started") "Sitzung beendet" else null,
                    if (t.merged) "zusammengeführt" else null,
                ).joinToString(" · ")
                if (sub.isNotEmpty()) Text(sub, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (col != "Erledigt") {
                IconButton(onClick = { confirm = true }) {
                    Icon(Icons.Outlined.TaskAlt, contentDescription = "Aufgabe erledigt", tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
    if (confirm) ConfirmTaskDone(vm, t) { confirm = false }
}

/** Rückfrage vor „Aufgabe erledigt“ (geht an den Rechner). */
@Composable
internal fun ConfirmTaskDone(vm: AppViewModel, t: TaskInfo, onClose: () -> Unit) {
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("Aufgabe erledigt?") },
        text = { Text("„${t.title}“ am Rechner als erledigt markieren?") },
        confirmButton = { TextButton(colors = textButtonColors(), onClick = { vm.markDone(t); onClose() }) { Text("Erledigt") } },
        dismissButton = { TextButton(colors = textButtonColors(), onClick = onClose) { Text("Abbrechen") } },
    )
}

/** Erledigte Aufgaben (der Rechner schickt höchstens die letzten 30). */
@Composable
internal fun DoneTasksScreen(vm: AppViewModel, projectId: String?) {
    val board = vm.board
    LazyColumn(contentPadding = listPadding) {
        if (statusPlaceholder(vm) || board == null) return@LazyColumn
        val done = board.doneTasks(projectId).reversed()
        if (done.isEmpty()) item { Empty("Keine.") }
        items(done, key = { "t-" + it.id }) { TaskRow(vm, board, it, showsProject = projectId == null) }
        if (done.isNotEmpty()) item { Hint("Der Rechner schickt die letzten 30 erledigten Aufgaben.", Modifier.padding(top = 4.dp)) }
    }
}

/** Projektauswahl im Blatt „Neu“. */
@Composable
internal fun ProjectPicker(st: Status, selected: String, onSelect: (String) -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    ExposedDropdownMenuBox(expanded = expanded, onExpandedChange = { expanded = it }) {
        OutlinedTextField(
            value = Logic.projectPath(st, selected), onValueChange = {}, readOnly = true,
            label = { Text("Projekt") },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded) },
            modifier = Modifier.fillMaxWidth().menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable),
        )
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }, modifier = Modifier.exposedDropdownSize()) {
            st.projects.forEach { p ->
                DropdownMenuItem(text = { Text(p.path) }, onClick = { onSelect(p.id); expanded = false })
            }
        }
    }
}
