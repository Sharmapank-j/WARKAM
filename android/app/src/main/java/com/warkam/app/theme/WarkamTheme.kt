package com.warkam.app.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Shared WARKAM design tokens (matches UI_DESIGN_SYSTEM.md).
val WarkamObsidian = Color(0xFF101114)
val WarkamGraphite = Color(0xFF191B21)
val WarkamSlate = Color(0xFF303238)
val WarkamAccent = Color(0xFFA5BAFF)
val WarkamVerified = Color(0xFF73CBA0)
val WarkamWarn = Color(0xFFE6B566)
val WarkamDanger = Color(0xFFE57373)
val WarkamText = Color(0xFFF4F5F7)
val WarkamMuted = Color(0xFFABB0BC)

private val DarkColors = darkColorScheme(
    primary = WarkamAccent,
    onPrimary = WarkamObsidian,
    secondary = WarkamVerified,
    onSecondary = WarkamObsidian,
    background = WarkamObsidian,
    onBackground = WarkamText,
    surface = WarkamGraphite,
    onSurface = WarkamText,
    surfaceVariant = WarkamSlate,
    onSurfaceVariant = WarkamMuted,
    outline = WarkamSlate,
    error = WarkamDanger,
    onError = WarkamObsidian,
)

@Composable
fun WarkamTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = DarkColors,
        content = content,
    )
}
