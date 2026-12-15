package de.comanu.aicockpit.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Inventory2
import androidx.compose.material.icons.outlined.PlaylistAdd
import androidx.compose.material.icons.outlined.Forum
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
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
import de.comanu.aicockpit.core.Bucket
import de.comanu.aicockpit.core.Logic
import de.comanu.aicockpit.core.Overview
import de.comanu.aicockpit.core.Project

/** Alle Projekte: oben die aktiven (zuletzt aktiv zuerst), darunter nach Ordnern gruppiert. Mit Suche. */
@Composable
internal fun ProjectsScreen(vm: AppViewModel) {
    var query by rememberSaveable { mutableStateOf("") }
    val board = vm.board
    LazyColumn(contentPadding = listPadding) {
        item(key = "search") { SearchField(query, { query = it }, "Projekt suchen") }
        if (statusPlaceholder(vm) || board == null) return@LazyColumn
        val all = board.status.projects
        when {
            all.isEmpty() -> item { Empty("Im AI-Cockpit gibt es noch keine Projekte.") }
            query.isNotBlank() -> {
                val hits = all.filter { Overview.matches(query, listOf(it.path)) }
                if (hits.isEmpty()) item { Empty("Nichts gefunden.") }
                items(hits, key = { "p-" + it.id }) { ProjectRow(vm, board, it, showsFolder = true) }
            }
            else -> {
                val active = board.activeProjects.take(8)
                if (active.isNotEmpty()) {
                    item(key = "h-active") { SectionTitle("Aktiv") }
                    items(active, key = { "a-" + it.id }) { ProjectRow(vm, board, it, showsFolder = true) }
                }
                for ((folder, list) in Overview.grouped(all)) {
                    item(key = "h-f-$folder") { SectionTitle(folder.ifEmpty { "Oberste Ebene" }) }
                    items(list, key = { "g-" + it.id }) { ProjectRow(vm, board, it) }
                }
            }
        }
    }
}

/** Projektzeile mit Zählern (Rückfrage / fertig / arbeitet / offene Aufgaben). */
@Composable
internal fun ProjectRow(vm: AppViewModel, board: Board, p: Project, showsFolder: Boolean = false) {
    val c = board.counts(p.id)
    val openTasks = board.openTasks(p.id).size
    val folder = Overview.folder(p.path)
    CockpitCard(onClick = { vm.open(Route.ProjectPage(p.id)) }, compact = true) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Outlined.Folder, null, Modifier.size(20.dp), tint = linkColor())
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text(Overview.name(p.path), fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (showsFolder && folder.isNotEmpty()) {
                    Text(folder, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            CountBadge(c[Bucket.QUESTION] ?: 0, bucketColor(Bucket.QUESTION))
            CountBadge(c[Bucket.REVIEW] ?: 0, bucketColor(Bucket.REVIEW))
            CountBadge(c[Bucket.WORKING] ?: 0, bucketColor(Bucket.WORKING))
            CountBadge(openTasks, Color.Unspecified, outlined = true)
        }
    }
}

/** Ein Projekt: laufende Sitzungen, offene Aufgaben, Erledigtes dahinter, Neues mit vorausgewähltem Projekt. */
@Composable
internal fun ProjectDetailScreen(vm: AppViewModel, projectId: String) {
    val board = vm.board
    LazyColumn(contentPadding = listPadding) {
        if (statusPlaceholder(vm) || board == null) return@LazyColumn
        val st = board.status
        val exists = st.projects.any { it.id == projectId }
        val sessions = board.sessions(projectId, setOf(Bucket.QUESTION, Bucket.REVIEW, Bucket.WORKING))
        val rest = board.sessions(projectId, setOf(Bucket.IDLE, Bucket.DONE)).size
        val openTasks = board.sortedByColumn(board.openTasks(projectId))
        val doneTasks = board.doneTasks(projectId).size

        if (!exists) item { Hint("Dieses Projekt gibt es am Rechner nicht mehr.", Modifier.padding(top = 8.dp)) }
        val folder = Overview.folder(Logic.projectPath(st, projectId))
        if (exists && folder.isNotEmpty()) item { Hint("Ordner: $folder", Modifier.padding(top = 4.dp)) }

        item(key = "hs") { SectionTitle("Sitzungen") }
        if (sessions.isEmpty()) item { Hint("Gerade nichts offen.", Modifier.padding(bottom = 8.dp)) }
        items(sessions, key = { "s-" + it.id }) { SessionRow(vm, board, it, showsProject = false) }
        if (rest > 0) item(key = "rest") {
            LinkRow(Icons.Outlined.Inventory2, "Erledigt & ruhend", rest) { vm.open(Route.Finished(projectId)) }
        }

        item(key = "ht") { SectionTitle("Aufgaben") }
        if (openTasks.isEmpty()) item { Hint("Keine offenen Aufgaben.", Modifier.padding(bottom = 8.dp)) }
        items(openTasks, key = { "t-" + it.id }) { TaskRow(vm, board, it, showsProject = false) }
        if (doneTasks > 0) item(key = "done") {
            LinkRow(Icons.Outlined.CheckCircle, "Erledigte Aufgaben", doneTasks) { vm.open(Route.DoneTasks(projectId)) }
        }

        if (exists) item(key = "new") {
            Row(Modifier.fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(colors = outlinedButtonColors(), onClick = { vm.openNew(isTask = true, projectId) }, modifier = Modifier.weight(1f)) {
                    Icon(Icons.Outlined.PlaylistAdd, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text("Neue Aufgabe")
                }
                OutlinedButton(colors = outlinedButtonColors(), onClick = { vm.openNew(isTask = false, projectId) }, modifier = Modifier.weight(1f)) {
                    Icon(Icons.Outlined.Forum, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text("Neue Sitzung")
                }
            }
        }
    }
}
