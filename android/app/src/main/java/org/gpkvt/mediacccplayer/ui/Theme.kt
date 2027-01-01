package org.gpkvt.mediacccplayer.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Surface
import androidx.tv.material3.darkColorScheme

/** Keeps content inside the area that every TV shows. */
val OverscanHorizontal = 48.dp
val OverscanVertical = 27.dp

private val Colors = darkColorScheme(
    primary = Color(0xFF8BD5CA),
    onPrimary = Color(0xFF00201C),
    primaryContainer = Color(0xFF1F4F49),
    onPrimaryContainer = Color(0xFFC3F2EA),
    secondaryContainer = Color(0xFF2A313B),
    onSecondaryContainer = Color(0xFFE2E6EC),
    background = Color(0xFF0E1116),
    onBackground = Color(0xFFE8EBF0),
    surface = Color(0xFF0E1116),
    onSurface = Color(0xFFE8EBF0),
    surfaceVariant = Color(0xFF1B2028),
    onSurfaceVariant = Color(0xFFAFB7C3),
    border = Color(0xFFE8EBF0),
)

@Composable
fun PlayerTheme(content: @Composable BoxScope.() -> Unit) {
    MaterialTheme(colorScheme = Colors) {
        Surface(modifier = Modifier.fillMaxSize()) {
            Box(Modifier.fillMaxSize(), content = content)
        }
    }
}
