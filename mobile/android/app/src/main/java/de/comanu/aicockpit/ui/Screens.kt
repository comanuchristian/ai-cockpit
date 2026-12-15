@file:OptIn(ExperimentalMaterial3Api::class)

package de.comanu.aicockpit.ui

import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Bolt
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Forum
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.MoreHoriz
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material.icons.outlined.PlaylistAdd
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.material3.Surface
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
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import de.comanu.aicockpit.AppViewModel
import de.comanu.aicockpit.Route
import de.comanu.aicockpit.Tab
import de.comanu.aicockpit.core.Computer
import de.comanu.aicockpit.core.Logic
import de.comanu.aicockpit.core.Overview
import de.comanu.aicockpit.core.PairLink
import kotlinx.coroutines.delay

/** Meldung mit Fehler-Kennzeichen für die Snackbar. */
private class ToastVisuals(override val message: String, val error: Boolean) : SnackbarVisuals {
    override val actionLabel: String? = null
    override val withDismissAction = false
    override val duration = SnackbarDuration.Short
}

/** Hauptansicht: Kopfzeile (Zurück, Rechner/Titel, „+“, Verbindungspunkt), Inhalt, vier Bereiche unten. */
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
    val main = pair == null && current != null
    val route = vm.path.lastOrNull()

    // Zurück-Taste: erst innerhalb des Bereichs zurück
    BackHandler(enabled = main && route != null) { vm.back() }

    Scaffold(
        topBar = { Header(vm, if (main) route else null) },
        bottomBar = { if (main) BottomTabs(vm) },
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
                route != null -> when (route) {
                    is Route.Session -> SessionDetailScreen(vm, route.id)
                    is Route.ProjectPage -> ProjectDetailScreen(vm, route.id)
                    is Route.Finished -> FinishedScreen(vm, route.projectId)
                    is Route.DoneTasks -> DoneTasksScreen(vm, route.projectId)
                }
                else -> when (vm.tab) {
                    Tab.NOW -> NowScreen(vm)
                    Tab.PROJECTS -> ProjectsScreen(vm)
                    Tab.TASKS -> TasksScreen(vm)
                    Tab.MORE -> MoreScreen(vm, onScan, { showPaste = true }, notificationsEnabled, onRequestNotifications)
                }
            }
        }
    }
    if (showPaste) PasteDialog(onDismiss = { showPaste = false }, onLink = { showPaste = false; vm.offerPairLink(it) })
    if (vm.showNew && main) NewSheet(vm)
}

@Composable
private fun Header(vm: AppViewModel, route: Route?) {
    val c = vm.current
    val s = vm.status
    // Regelmäßig neu zeichnen, damit „vor x min“ stimmt
    var tick by remember { mutableStateOf(0) }
    LaunchedEffect(Unit) { while (true) { delay(30_000); tick++ } }
    val routeTitle = when (route) {
        is Route.Session -> s?.sessions?.find { it.id == route.id }?.title?.ifBlank { null } ?: "Sitzung"
        is Route.ProjectPage -> s?.projects?.find { it.id == route.id }?.let { Overview.name(it.path) } ?: "Projekt"
        is Route.Finished -> "Erledigt & ruhend"
        is Route.DoneTasks -> "Erledigte Aufgaben"
        null -> null
    }
    TopAppBar(
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
        navigationIcon = {
            if (route != null) IconButton(onClick = { vm.back() }) { Icon(Icons.AutoMirrored.Outlined.ArrowBack, "Zurück") }
        },
        title = {
            Column {
                Text(routeTitle ?: "AI-Cockpit", fontWeight = FontWeight.SemiBold, fontSize = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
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
            if (c != null && vm.pairLink == null) {
                if (vm.tab != Tab.MORE && s != null && s.projects.isNotEmpty()) NewButton(vm, (route as? Route.ProjectPage)?.id)
                val colors = LocalStateColors.current
                val dot = when {
                    vm.statusError != null -> colors.red
                    s != null -> colors.green
                    else -> MaterialTheme.colorScheme.outlineVariant
                }
                Box(Modifier.padding(start = 4.dp, end = 16.dp).size(10.dp).clip(CircleShape).background(dot))
            }
        },
    )
}

/** „+“: neue Aufgabe oder Sitzung, optional im gegebenen Projekt. */
@Composable
private fun NewButton(vm: AppViewModel, projectId: String?) {
    var menu by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { menu = true }) { Icon(Icons.Outlined.Add, "Neu") }
        DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
            DropdownMenuItem(
                text = { Text("Neue Aufgabe") }, leadingIcon = { Icon(Icons.Outlined.PlaylistAdd, null) },
                onClick = { menu = false; vm.openNew(isTask = true, projectId) },
            )
            DropdownMenuItem(
                text = { Text("Neue Sitzung") }, leadingIcon = { Icon(Icons.Outlined.Forum, null) },
                onClick = { menu = false; vm.openNew(isTask = false, projectId) },
            )
        }
    }
}

@Composable
private fun BottomTabs(vm: AppViewModel) {
    val needsMe = vm.board?.needsMeCount ?: 0
    NavigationBar(containerColor = MaterialTheme.colorScheme.surfaceContainer) {
        Tab.entries.forEach { t ->
            val icon: ImageVector = when (t) {
                Tab.NOW -> Icons.Outlined.Bolt
                Tab.PROJECTS -> Icons.Outlined.Folder
                Tab.TASKS -> Icons.Outlined.Checklist
                Tab.MORE -> Icons.Outlined.MoreHoriz
            }
            NavigationBarItem(
                selected = vm.tab == t,
                onClick = { vm.selectTab(t) },
                icon = {
                    if (t == Tab.NOW && needsMe > 0) BadgedBox(badge = { Badge { Text("$needsMe") } }) { Icon(icon, null) }
                    else Icon(icon, null)
                },
                label = { Text(t.label) },
                colors = NavigationBarItemDefaults.colors(indicatorColor = MaterialTheme.colorScheme.primaryContainer),
            )
        }
    }
}

// ---------- Neu (Blatt über „+“) ----------

@Composable
private fun NewSheet(vm: AppViewModel) {
    val st = vm.status ?: return
    if (st.projects.isEmpty()) return
    val f = vm.form
    if (st.projects.none { it.id == f.projectId }) vm.form = f.copy(projectId = st.projects.first().id)
    Dialog(onDismissRequest = { vm.showNew = false }, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Column(Modifier.fillMaxSize().imePadding()) {
                TopAppBar(
                    colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
                    navigationIcon = { IconButton(onClick = { vm.showNew = false }) { Icon(Icons.Outlined.Close, "Schließen") } },
                    title = { Text(if (f.isTask) "Neue Aufgabe" else "Neue Sitzung", fontWeight = FontWeight.SemiBold) },
                )
                Column(Modifier.verticalScroll(rememberScrollState()).padding(listPadding)) {
                    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(bottom = 12.dp)) {
                        SegmentedButton(selected = f.isTask, onClick = { vm.form = vm.form.copy(isTask = true) }, shape = SegmentedButtonDefaults.itemShape(0, 2)) { Text("Kanban-Aufgabe") }
                        SegmentedButton(selected = !f.isTask, onClick = { vm.form = vm.form.copy(isTask = false) }, shape = SegmentedButtonDefaults.itemShape(1, 2)) { Text("Neue Sitzung") }
                    }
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
