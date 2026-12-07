package de.comanu.aicockpit.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/** Farben wie in der Web-App (relay/public/style.css): Akzent #F0B328, helles und dunkles Schema. */
val Accent = Color(0xFFF0B328)
val OnAccent = Color(0xFF1C1C1A)

@Immutable
data class StateColors(val green: Color, val orange: Color, val blue: Color, val red: Color, val muted: Color)

private val LightStates = StateColors(Color(0xFF3D8B37), Color(0xFFE0621B), Color(0xFF2F6FD0), Color(0xFFC0392B), Color(0xFF6B6B68))
private val DarkStates = StateColors(Color(0xFF5DB257), Color(0xFFF08040), Color(0xFF6A9FF0), Color(0xFFE05A4A), Color(0xFF9A9A96))

val LocalStateColors = staticCompositionLocalOf { LightStates }

private val Light = lightColorScheme(
    primary = Accent, onPrimary = OnAccent,
    primaryContainer = Color(0xFFFBE3A6), onPrimaryContainer = OnAccent,
    secondaryContainer = Color(0xFFFBE3A6), onSecondaryContainer = OnAccent,
    background = Color(0xFFFAF8F3), onBackground = Color(0xFF23231F),
    surface = Color(0xFFFAF8F3), onSurface = Color(0xFF23231F),
    surfaceContainer = Color(0xFFFFFFFF), surfaceContainerLow = Color(0xFFFFFFFF), surfaceContainerHigh = Color(0xFFF1EFE9),
    surfaceVariant = Color(0xFFF1EFE9), onSurfaceVariant = Color(0xFF6B6B68),
    outline = Color(0xFFCFCCC4), outlineVariant = Color(0xFFE4E2DC),
    error = Color(0xFFC0392B),
)

private val Dark = darkColorScheme(
    primary = Accent, onPrimary = OnAccent,
    primaryContainer = Color(0xFF5A4512), onPrimaryContainer = Color(0xFFFBE3A6),
    secondaryContainer = Color(0xFF4A3B14), onSecondaryContainer = Color(0xFFFBE3A6),
    background = Color(0xFF14161C), onBackground = Color(0xFFE8E6E1),
    surface = Color(0xFF14161C), onSurface = Color(0xFFE8E6E1),
    surfaceContainer = Color(0xFF1E2129), surfaceContainerLow = Color(0xFF1E2129), surfaceContainerHigh = Color(0xFF262A34),
    surfaceVariant = Color(0xFF262A34), onSurfaceVariant = Color(0xFF9A9A96),
    outline = Color(0xFF454B5A), outlineVariant = Color(0xFF2E3340),
    error = Color(0xFFE05A4A),
)

@Composable
fun CockpitTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    androidx.compose.runtime.CompositionLocalProvider(LocalStateColors provides if (dark) DarkStates else LightStates) {
        MaterialTheme(colorScheme = if (dark) Dark else Light, content = content)
    }
}

/** Akzentfarbe als Schrift ist auf hellem Grund zu blass: Textknöpfe dort in dunklem Bernstein. */
@Composable
fun linkColor(): Color = if (isSystemInDarkTheme()) Accent else Color(0xFF7A5300)

@Composable
fun textButtonColors() = androidx.compose.material3.ButtonDefaults.textButtonColors(contentColor = linkColor())

@Composable
fun outlinedButtonColors() = androidx.compose.material3.ButtonDefaults.outlinedButtonColors(contentColor = linkColor())
