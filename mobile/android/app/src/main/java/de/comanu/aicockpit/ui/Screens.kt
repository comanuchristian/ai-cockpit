@file:OptIn(ExperimentalMaterial3Api::class)

package de.comanu.aicockpit.ui

import android.content.ClipboardManager
import android.content.Context
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Send
import androidx.compose.material.icons.outlined.AddCircleOutline
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Forum
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.MoreHoriz
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarVisuals
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import de.comanu.aicockpit.AppViewModel
import de.comanu.aicockpit.Tab
import de.comanu.aicockpit.core.Computer
import de.comanu.aicockpit.core.Logic
import de.comanu.aicockpit.core.PairLink
import de.comanu.aicockpit.core.SessionInfo
import de.comanu.aicockpit.core.Status
import kotlinx.coroutines.delay

/** Meldung mit Fehler-Kennzeichen für die Snackbar. */
private class ToastVisuals(override val message: String, val error: Boolean) : SnackbarVisuals {
    override val actionLabel: String? = null
    override val withDismissAction = false
    override val duration = SnackbarDuration.Short
}

/** Hauptansicht: Kopf mit Rechner und Verbindungspunkt, Inhalt, Tab-Leiste unten. */
@Composable
fun CockpitApp(
    vm: AppViewModel,
    onScan: () -> Unit,
    notificationsEnabled: Boolean,
    onRequestNotifications: () -> Unit,
) {
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(Unit) {
        vm.toasts.collect { snackbar.showSnackbar(ToastVisuals(it.text, it.error)) }
    }
    var showPaste by remember { mutableStateOf(false) }
    val current = vm.current
    val pair = vm.pairLink

    Scaffold(
        topBar = { Header(vm) },
        bottomBar = { if (pair == null && current != null) BottomTabs(vm) },
        snackbarHost = {
            SnackbarHost(snackbar) { data ->
                val err = (data.visuals as? ToastVisuals)?.error == true
                Snackbar(
                    snackbarData = data,
                    containerColor = if (err) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.inverseSurface,
                    contentColor = if (err) Color.White else MaterialTheme.colorScheme.inverseOnSurface,
                )
            }
        },
    ) { padding ->
        // Innenabstand der Leisten verbrauchen, damit die Tastatur nicht doppelt Platz nimmt
        Box(Modifier.padding(padding).consumeWindowInsets(padding).imePadding().fillMaxSize()) {
            when {
                pair != null -> PairScreen(vm, pair)
                current == null -> WelcomeScreen(onScan = onScan, onPaste = { showPaste = true })
                else -> when (vm.tab) {
                    Tab.SESSIONS -> SessionsScreen(vm)
                    Tab.TASKS -> TasksScreen(vm)
                    Tab.NEW -> NewScreen(vm)
                    Tab.MORE -> MoreScreen(vm, onScan, { showPaste = true }, notificationsEnabled, onRequestNotifications)
                }
            }
        }
    }
    if (showPaste) PasteDialog(onDismiss = { showPaste = false }, onLink = { showPaste = false; vm.offerPairLink(it) })
}

@Composable
private fun Header(vm: AppViewModel) {
    val c = vm.current
    val s = vm.status
    // Einmal pro Minute neu zeichnen, damit „vor x min“ stimmt
    var tick by remember { mutableStateOf(0) }
    LaunchedEffect(Unit) { while (true) { delay(30_000); tick++ } }
    TopAppBar(
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
        title = {
            Column {
                Text("AI-Cockpit", fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
                val sub = when {
                    vm.pairLink != null -> "Koppeln"
                    c == null -> "nicht gekoppelt"
                    s != null -> "${s.computer ?: c.macName} · Stand ${Logic.ago(s.ts)}".also { tick }
                    else -> c.macName
                }
                Text(sub, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        },
        actions = {
            if (c != null) {
                val colors = LocalStateColors.current
                val dot = when {
                    vm.statusError != null -> colors.red
                    s != null -> colors.green
                    else -> MaterialTheme.colorScheme.outlineVariant
                }
                Box(Modifier.padding(end = 16.dp).size(10.dp).clip(CircleShape).background(dot))
            }
        },
    )
}

@Composable
private fun BottomTabs(vm: AppViewModel) {
    val attention = vm.status?.let { Logic.attentionCount(it) } ?: 0
    NavigationBar(containerColor = MaterialTheme.colorScheme.surfaceContainer) {
        Tab.entries.forEach { t ->
            val icon: ImageVector = when (t) {
                Tab.SESSIONS -> Icons.Outlined.Forum
                Tab.TASKS -> Icons.Outlined.Checklist
                Tab.NEW -> Icons.Outlined.AddCircleOutline
                Tab.MORE -> Icons.Outlined.MoreHoriz
            }
            NavigationBarItem(
                selected = vm.tab == t,
                onClick = { vm.tab = t },
                icon = {
                    if (t == Tab.SESSIONS && attention > 0) BadgedBox(badge = { Badge { Text("$attention") } }) { Icon(icon, null) }
                    else Icon(icon, null)
                },
                label = { Text(t.label) },
                colors = NavigationBarItemDefaults.colors(indicatorColor = MaterialTheme.colorScheme.primaryContainer),
            )
        }
    }
}

// ---------- Bausteine ----------

@Composable
private fun CockpitCard(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Card(
        modifier = modifier.fillMaxWidth().padding(bottom = 10.dp),
        shape = RoundedCornerShape(14.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
        border = CardDefaults.outlinedCardBorder().copy(brush = androidx.compose.ui.graphics.SolidColor(MaterialTheme.colorScheme.outlineVariant)),
    ) { Column(Modifier.padding(horizontal = 14.dp, vertical = 12.dp)) { content() } }
}

@Composable
private fun SectionTitle(text: String) {
    Text(
        text.uppercase(),
        modifier = Modifier.padding(top = 18.dp, bottom = 8.dp),
        fontSize = 13.sp, letterSpacing = 0.5.sp,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun Hint(text: String, modifier: Modifier = Modifier) {
    Text(text, modifier = modifier, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
private fun Empty(text: String) {
    Text(
        text,
        modifier = Modifier.fillMaxWidth().padding(vertical = 30.dp, horizontal = 10.dp),
        textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun StatusChip(s: SessionInfo) {
    val colors = LocalStateColors.current
    val bg = when {
        s.agent == "shell" && s.status != "exited" -> null
        s.status == "needs_input" -> colors.orange
        s.status == "waiting" -> colors.green
        s.status == "working" -> colors.blue
        else -> null
    }
    Text(
        Logic.statusLabel(s),
        modifier = Modifier
            .clip(RoundedCornerShape(99.dp))
            .background(bg ?: MaterialTheme.colorScheme.onSurface.copy(alpha = 0.1f))
            .padding(horizontal = 8.dp, vertical = 2.dp),
        fontSize = 12.sp,
        color = if (bg != null) Color.White else MaterialTheme.colorScheme.onSurface,
        maxLines = 1,
    )
}

/** Inhalt der Tabs „Sitzungen“, „Aufgaben“, „Neu“: Platzhalter, solange kein Stand da ist. */
private fun LazyListScope.statusPlaceholder(vm: AppViewModel): Boolean {
    if (vm.status != null) {
        vm.statusError?.let { item { Hint(it, Modifier.padding(bottom = 10.dp)) } }
        return false
    }
    item {
        Column(Modifier.fillMaxWidth().padding(top = 30.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            if (vm.statusError == null) CircularProgressIndicator(Modifier.size(28.dp), strokeWidth = 3.dp)
            Empty(vm.statusError ?: "Lade …")
        }
    }
    return true
}

private val listPadding = PaddingValues(start = 14.dp, end = 14.dp, top = 8.dp, bottom = 24.dp)

// ---------- Sitzungen ----------

@Composable
private fun SessionsScreen(vm: AppViewModel) {
    val st = vm.status
    val sessions = st?.let { Logic.sortSessions(it.sessions) } ?: emptyList()
    val listState = rememberLazyListState()
    // Aus einer Mitteilung geöffnet: zur Sitzung springen
    LaunchedEffect(vm.focusSession, sessions.size) {
        val idx = sessions.indexOfFirst { it.id == vm.focusSession }
        if (idx >= 0) {
            listState.animateScrollToItem(idx + if (vm.statusError != null) 1 else 0)
            vm.focusSession = null
        }
    }
    LazyColumn(state = listState, contentPadding = listPadding) {
        if (statusPlaceholder(vm)) return@LazyColumn
        if (sessions.isEmpty()) item { Empty("Keine laufenden Sitzungen. Starte eine unter „Neu“.") }
        items(sessions, key = { it.id }) { SessionCard(vm, st!!, it) }
    }
}

@Composable
private fun SessionCard(vm: AppViewModel, st: Status, s: SessionInfo) {
    CockpitCard(Modifier.animateContentSize()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(s.title.ifBlank { "Sitzung" }, fontWeight = FontWeight.SemiBold, fontSize = 16.sp)
                Text(
                    "${Logic.projectPath(st, s.projectId)} · ${Logic.ago(s.lastActivity)}",
                    fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Spacer(Modifier.width(8.dp))
            StatusChip(s)
        }
        // Rückfragen nur lesend: Die Auswahl trifft man am Rechner.
        s.questions.forEach { q ->
            Column(Modifier.padding(top = 10.dp)) {
                q.header?.takeIf { it.isNotBlank() }?.let { Text(it, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                Text(q.question, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                q.options.forEach { o ->
                    Text(
                        "• " + o.label + (o.description?.takeIf { it.isNotBlank() }?.let { " – $it" } ?: ""),
                        fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(start = 6.dp, top = 2.dp),
                    )
                }
                Hint("Bitte am Rechner beantworten.", Modifier.padding(top = 4.dp))
            }
        }
        s.reply?.takeIf { it.isNotBlank() }?.let { reply ->
            val long = reply.length > 320
            val open = s.id in vm.openReplies
            Text(
                if (long && !open) Logic.shortReply(reply) else reply,
                fontSize = 14.sp,
                modifier = Modifier
                    .padding(top = 10.dp)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(MaterialTheme.colorScheme.onSurface.copy(alpha = 0.05f))
                    .clickable(enabled = long) { if (open) vm.openReplies.remove(s.id) else vm.openReplies.add(s.id) }
                    .padding(10.dp),
            )
            if (long) Hint(if (open) "Tippen zum Einklappen" else "Tippen für die ganze Antwort", Modifier.padding(top = 2.dp))
        }
        if (Logic.canSend(s)) {
            Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.Bottom) {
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
    }
}

// ---------- Aufgaben ----------

@Composable
private fun TasksScreen(vm: AppViewModel) {
    val st = vm.status
    LazyColumn(contentPadding = listPadding) {
        if (statusPlaceholder(vm) || st == null) return@LazyColumn
        if (st.tasks.isEmpty()) {
            item { Empty("Noch keine Aufgaben. Lege eine unter „Neu“ an.") }
            return@LazyColumn
        }
        val grouped = st.tasks.groupBy { Logic.taskColumn(it, st.sessions) }
        for (col in Logic.taskColumns) {
            val list = grouped[col].orEmpty()
            if (list.isEmpty()) continue
            item(key = "h-$col") { SectionTitle("$col (${list.size})") }
            items(list.take(if (col == "Erledigt") 10 else 100), key = { "t-" + it.id }) { t ->
                CockpitCard {
                    Text(t.title.ifBlank { "Aufgabe" }, fontWeight = FontWeight.SemiBold, fontSize = 16.sp)
                    Text(Logic.projectPath(st, t.projectId), fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

// ---------- Neu ----------

@Composable
private fun NewScreen(vm: AppViewModel) {
    val st = vm.status
    if (st == null) {
        LazyColumn(contentPadding = listPadding) { statusPlaceholder(vm) }
        return
    }
    if (st.projects.isEmpty()) {
        Column(Modifier.padding(listPadding)) { Empty("Im AI-Cockpit gibt es noch keine Projekte.") }
        return
    }
    val f = vm.form
    if (st.projects.none { it.id == f.projectId }) vm.form = f.copy(projectId = st.projects.first().id)
    Column(Modifier.verticalScroll(rememberScrollState()).padding(listPadding)) {
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(bottom = 12.dp)) {
            SegmentedButton(selected = f.isTask, onClick = { vm.form = vm.form.copy(isTask = true) }, shape = SegmentedButtonDefaults.itemShape(0, 2)) { Text("Kanban-Aufgabe") }
            SegmentedButton(selected = !f.isTask, onClick = { vm.form = vm.form.copy(isTask = false) }, shape = SegmentedButtonDefaults.itemShape(1, 2)) { Text("Neue Sitzung") }
        }
        CockpitCard {
            ProjectPicker(st, vm.form.projectId) { vm.form = vm.form.copy(projectId = it) }
            if (f.isTask) {
                OutlinedTextField(
                    value = f.title, onValueChange = { vm.form = vm.form.copy(title = it.take(500)) },
                    label = { Text("Titel") }, placeholder = { Text("z. B. Login-Fehler beheben") },
                    singleLine = true, modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
                )
            }
            OutlinedTextField(
                value = f.text, onValueChange = { vm.form = vm.form.copy(text = it.take(20_000)) },
                label = { Text(if (f.isTask) "Beschreibung (optional)" else "Erste Nachricht an Claude") },
                placeholder = { Text(if (f.isTask) "Was genau soll passieren?" else "Was soll Claude tun?") },
                minLines = 4, modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
            )
            if (f.isTask) {
                Row(Modifier.fillMaxWidth().padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("Gleich starten")
                        Hint("Eigener Worktree und eigene Sitzung")
                    }
                    Switch(checked = f.start, onCheckedChange = { vm.form = vm.form.copy(start = it) })
                }
            }
            Button(
                onClick = { vm.submitNew() }, enabled = !vm.busy,
                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            ) {
                Icon(Icons.Outlined.Lock, null, Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text("Verschlüsselt senden", fontWeight = FontWeight.SemiBold)
            }
            Hint("Der Auftrag wird auf diesem Gerät verschlüsselt. Nur dein AI-Cockpit kann ihn öffnen.", Modifier.padding(top = 10.dp))
        }
    }
}

@Composable
private fun ProjectPicker(st: Status, selected: String, onSelect: (String) -> Unit) {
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

// ---------- Mehr ----------

@Composable
private fun MoreScreen(
    vm: AppViewModel,
    onScan: () -> Unit,
    onPaste: () -> Unit,
    notificationsEnabled: Boolean,
    onRequestNotifications: () -> Unit,
) {
    var confirmRemove by remember { mutableStateOf<Computer?>(null) }
    val st = vm.status
    Column(Modifier.verticalScroll(rememberScrollState()).padding(listPadding)) {
        if (st == null) Hint(vm.statusError ?: "Lade Stand …", Modifier.padding(top = 4.dp))

        SectionTitle("Mitteilungen")
        CockpitCard {
            when {
                !vm.pushConfigured -> Hint("Mitteilungen sind in dieser Version der App nicht eingerichtet.")
                st?.push?.allowed == false -> Hint("Mitteilungen sind für diesen Rechner nicht freigeschaltet.")
                !notificationsEnabled -> {
                    Hint("Mitteilungen sind auf diesem Gerät ausgeschaltet. Dann erfährst du Rückfragen erst, wenn du die App öffnest.")
                    OutlinedButton(colors = outlinedButtonColors(), onClick = onRequestNotifications, modifier = Modifier.padding(top = 8.dp)) {
                        Icon(Icons.Outlined.Notifications, null, Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("Mitteilungen erlauben")
                    }
                }
                st?.push?.enabled == true -> Hint("Eingeschaltet: Du bekommst eine Mitteilung bei Rückfragen und fertigen Sitzungen.")
                else -> Hint("Werden eingerichtet, sobald der Rechner das Gerät bestätigt hat.")
            }
        }

        val pending = vm.pendingForCurrent
        if (pending.isNotEmpty()) {
            SectionTitle("Unterwegs (${pending.size})")
            pending.reversed().forEach { p ->
                CockpitCard {
                    Text(p.label, fontSize = 14.sp)
                    Hint("verschickt ${Logic.ago(p.at)} · wartet auf den Rechner")
                }
            }
        }

        SectionTitle("Letzte Aufträge")
        val results = st?.results.orEmpty().reversed()
        if (results.isEmpty()) Hint("Noch keine.")
        results.forEach { r ->
            CockpitCard {
                Text(
                    (if (r.ok) "✓ " else "✗ ") + r.text, fontSize = 14.sp,
                    color = if (r.ok) MaterialTheme.colorScheme.onSurface else LocalStateColors.current.red,
                )
                Hint(Logic.ago(r.at))
            }
        }

        SectionTitle("Gekoppelte Rechner")
        vm.computers.forEach { c ->
            val isCurrent = c.key == vm.current?.key
            CockpitCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(c.macName, fontWeight = FontWeight.SemiBold)
                        Hint("als „${c.name}“ · ${c.relay.removePrefix("https://")}" + if (!c.confirmed) " · unbestätigt" else "")
                    }
                    if (!isCurrent) TextButton(colors = textButtonColors(), onClick = { vm.select(c) }) { Text("Wählen") }
                    else Text("aktiv", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(horizontal = 8.dp))
                    TextButton(colors = textButtonColors(), onClick = { confirmRemove = c }) { Text("Löschen") }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(colors = outlinedButtonColors(), onClick = onScan, modifier = Modifier.weight(1f)) {
                Icon(Icons.Outlined.QrCodeScanner, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text("QR-Code scannen")
            }
            OutlinedButton(colors = outlinedButtonColors(), onClick = onPaste, modifier = Modifier.weight(1f)) {
                Icon(Icons.Outlined.ContentPaste, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text("Link einfügen")
            }
        }
        Hint("Weiteren Rechner koppeln: dort im AI-Cockpit unter Einstellungen → Smartphone den QR-Code anzeigen.", Modifier.padding(top = 8.dp))
        Spacer(Modifier.height(12.dp))
        Hint("Alle Aufträge werden auf diesem Gerät Ende-zu-Ende-verschlüsselt. Das Relay sieht nur Chiffretext.")
    }
    confirmRemove?.let { c ->
        AlertDialog(
            onDismissRequest = { confirmRemove = null },
            title = { Text("Kopplung löschen?") },
            text = { Text("Kopplung mit „${c.macName}“ auf diesem Gerät löschen? Im AI-Cockpit das Gerät bitte ebenfalls entfernen.") },
            confirmButton = { TextButton(colors = textButtonColors(), onClick = { vm.remove(c); confirmRemove = null }) { Text("Löschen") } },
            dismissButton = { TextButton(colors = textButtonColors(), onClick = { confirmRemove = null }) { Text("Abbrechen") } },
        )
    }
}

// ---------- Koppeln ----------

@Composable
private fun WelcomeScreen(onScan: () -> Unit, onPaste: () -> Unit) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(listPadding)) {
        CockpitCard {
            Text("Mit deinem AI-Cockpit verbinden", fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            listOf(
                "Am Rechner im AI-Cockpit die Einstellungen öffnen (Zahnrad unten links).",
                "Unter „Smartphone“ die Fernsteuerung einschalten und „Smartphone koppeln“ wählen.",
                "Den QR-Code hier mit „QR-Code scannen“ erfassen – oder mit der Kamera-App, dann öffnet sich diese App von selbst.",
            ).forEachIndexed { i, s -> Text("${i + 1}. $s", modifier = Modifier.padding(top = 8.dp)) }
            Button(onClick = onScan, modifier = Modifier.fillMaxWidth().padding(top = 16.dp)) {
                Icon(Icons.Outlined.QrCodeScanner, null, Modifier.size(18.dp)); Spacer(Modifier.width(8.dp)); Text("QR-Code scannen", fontWeight = FontWeight.SemiBold)
            }
            OutlinedButton(colors = outlinedButtonColors(), onClick = onPaste, modifier = Modifier.fillMaxWidth().padding(top = 8.dp)) {
                Icon(Icons.Outlined.ContentPaste, null, Modifier.size(18.dp)); Spacer(Modifier.width(8.dp)); Text("Link einfügen")
            }
        }
        Hint(
            "Aufträge und Stand werden zwischen diesem Gerät und deinem Rechner Ende-zu-Ende-verschlüsselt. " +
                "Der Relay-Server leitet nur Chiffretext weiter.",
            Modifier.padding(top = 6.dp),
        )
    }
}

@Composable
private fun PairScreen(vm: AppViewModel, link: PairLink) {
    var name by rememberSaveable(link.box) { mutableStateOf(vm.defaultDeviceName) }
    Column(Modifier.verticalScroll(rememberScrollState()).padding(listPadding)) {
        CockpitCard {
            Text("Mit „${link.macName}“ koppeln", fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            Hint(
                "Dieses Gerät nutzt einen eigenen Schlüssel. Aufträge werden damit verschlüsselt, " +
                    "nur dein AI-Cockpit kann sie öffnen. Der Server sieht nichts davon.",
                Modifier.padding(top = 8.dp),
            )
            Hint("Relay: ${link.relay}", Modifier.padding(top = 6.dp))
            OutlinedTextField(
                value = name, onValueChange = { name = it.take(60) },
                label = { Text("Name dieses Geräts") }, singleLine = true,
                modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
            )
            Button(
                onClick = { vm.pair(link, name) }, enabled = !vm.busy,
                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            ) { Text("Koppeln", fontWeight = FontWeight.SemiBold) }
            TextButton(colors = textButtonColors(), onClick = { vm.pairLink = null }, modifier = Modifier.fillMaxWidth()) { Text("Abbrechen") }
        }
    }
}

@Composable
private fun PasteDialog(onDismiss: () -> Unit, onLink: (String) -> Unit) {
    val context = LocalContext.current
    var text by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Kopplungs-Link einfügen") },
        text = {
            Column {
                Hint("Im AI-Cockpit unter dem QR-Code „Link kopieren“ wählen und ihn hier einfügen.")
                OutlinedTextField(
                    value = text, onValueChange = { text = it },
                    placeholder = { Text("https://…/pair#pair=…") },
                    modifier = Modifier.fillMaxWidth().padding(top = 10.dp), maxLines = 4,
                )
                TextButton(colors = textButtonColors(), onClick = {
                    val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                    clip.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)?.let { text = it.toString() }
                }) { Text("Aus der Zwischenablage") }
            }
        },
        confirmButton = { TextButton(colors = textButtonColors(), onClick = { onLink(text) }, enabled = text.isNotBlank()) { Text("Weiter") } },
        dismissButton = { TextButton(colors = textButtonColors(), onClick = onDismiss) { Text("Abbrechen") } },
    )
}
