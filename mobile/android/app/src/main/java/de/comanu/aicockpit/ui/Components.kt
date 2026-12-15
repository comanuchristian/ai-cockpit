package de.comanu.aicockpit.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import de.comanu.aicockpit.AppViewModel
import de.comanu.aicockpit.core.Bucket
import de.comanu.aicockpit.core.Logic
import de.comanu.aicockpit.core.SessionInfo

// Gemeinsame Bausteine der Ansichten.

internal val listPadding = PaddingValues(start = 14.dp, end = 14.dp, top = 8.dp, bottom = 24.dp)

/** Karte; mit [onClick]/[onLongClick] antippbar bzw. lange drückbar. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun CockpitCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    onLongClick: (() -> Unit)? = null,
    compact: Boolean = false,
    content: @Composable () -> Unit,
) {
    val shape = RoundedCornerShape(14.dp)
    Card(
        modifier = modifier.fillMaxWidth().padding(bottom = if (compact) 8.dp else 10.dp),
        shape = shape,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
        border = CardDefaults.outlinedCardBorder().copy(brush = SolidColor(MaterialTheme.colorScheme.outlineVariant)),
    ) {
        val click = if (onClick != null || onLongClick != null) {
            Modifier.clip(shape).combinedClickable(onClick = onClick ?: {}, onLongClick = onLongClick)
        } else Modifier
        Column(click.fillMaxWidth().padding(horizontal = 14.dp, vertical = if (compact) 10.dp else 12.dp)) { content() }
    }
}

@Composable
internal fun SectionTitle(text: String, dot: Color? = null) {
    Row(Modifier.padding(top = 18.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        if (dot != null) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(dot))
            Spacer(Modifier.width(6.dp))
        }
        Text(text.uppercase(), fontSize = 13.sp, letterSpacing = 0.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
internal fun Hint(text: String, modifier: Modifier = Modifier) {
    Text(text, modifier = modifier, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
internal fun Empty(text: String) {
    Text(
        text,
        modifier = Modifier.fillMaxWidth().padding(vertical = 30.dp, horizontal = 10.dp),
        textAlign = TextAlign.Center,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
internal fun bucketColor(b: Bucket): Color {
    val c = LocalStateColors.current
    return when (b) {
        Bucket.QUESTION -> c.orange
        Bucket.REVIEW -> c.green
        Bucket.WORKING -> c.blue
        Bucket.IDLE, Bucket.DONE -> c.muted
    }
}

@Composable
internal fun StatusChip(s: SessionInfo) {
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

/** Zähler in Farbe (z. B. Rückfragen eines Projekts); 0 wird nicht gezeigt. */
@Composable
internal fun CountBadge(n: Int, color: Color, outlined: Boolean = false) {
    if (n <= 0) return
    Text(
        "$n",
        modifier = Modifier
            .padding(start = 4.dp)
            .clip(RoundedCornerShape(99.dp))
            .background(if (outlined) MaterialTheme.colorScheme.onSurface.copy(alpha = 0.08f) else color)
            .padding(horizontal = 7.dp, vertical = 1.dp),
        fontSize = 12.sp, fontWeight = FontWeight.SemiBold,
        color = if (outlined) MaterialTheme.colorScheme.onSurfaceVariant else Color.White,
    )
}

/** Zeile, die zu einer weiteren Liste führt („Erledigt & ruhend (3)“). */
@Composable
internal fun LinkRow(icon: ImageVector, text: String, count: Int, onClick: () -> Unit) {
    CockpitCard(onClick = onClick, compact = true) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.width(10.dp))
            Text(text, Modifier.weight(1f))
            CountBadge(count, Color.Unspecified, outlined = true)
            Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
internal fun SearchField(value: String, onChange: (String) -> Unit, placeholder: String) {
    OutlinedTextField(
        value = value, onValueChange = { onChange(it.take(200)) },
        modifier = Modifier.fillMaxWidth().padding(bottom = 4.dp),
        placeholder = { Text(placeholder) },
        leadingIcon = { Icon(Icons.Outlined.Search, null) },
        trailingIcon = {
            if (value.isNotEmpty()) IconButton(onClick = { onChange("") }) { Icon(Icons.Outlined.Close, "Suche leeren") }
        },
        singleLine = true,
        shape = RoundedCornerShape(12.dp),
    )
}

/** Platzhalter, solange kein Stand da ist; sonst ggf. Fehlerhinweis. Gibt true zurück, wenn nichts weiter zu zeigen ist. */
internal fun LazyListScope.statusPlaceholder(vm: AppViewModel): Boolean {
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

/** Abgeschickte Aufträge, deren Ergebnis noch aussteht. */
internal fun LazyListScope.pendingSection(vm: AppViewModel) {
    val list = vm.pendingForCurrent
    if (list.isEmpty()) return
    item(key = "pending-h") { SectionTitle("Unterwegs (${list.size})") }
    items(list.reversed().size) { i ->
        val p = list.reversed()[i]
        CockpitCard(compact = true) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                CircularProgressIndicator(Modifier.size(16.dp), strokeWidth = 2.dp)
                Column {
                    Text(p.label, fontSize = 14.sp, maxLines = 1)
                    Hint("wartet auf den Rechner · ${Logic.ago(p.at)}")
                }
            }
        }
    }
}
