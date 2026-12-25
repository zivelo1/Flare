package com.flare.mesh.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// The look of Flare: a signal flare over the sea at night. The iOS app uses the
// same colours (Util/Design.swift).

/** The sky and the sea of the horizon. The same in light and dark mode. */
val Night = Color(0xFF10172B)
val NightSea = Color(0xFF0A0F1E)
val Dusk = Color(0xFF34305E)
val Flare = Color(0xFFFF6B35)
val Glow = Color(0xFFFFC857)
val Sky = Brush.verticalGradient(listOf(Night, Dusk))

private val LightPage = Color(0xFFEEF1F7)
private val LightInk = Color(0xFF141A2A)
private val LightQuiet = Color(0xFF566074)
private val LightField = Color(0xFFE1E6F0)
private val DarkPage = Color(0xFF0C1222)
private val DarkInk = Color(0xFFEDF0F8)
private val DarkQuiet = Color(0xFFA3ADC2)
private val DarkField = Color(0xFF232E4A)
private val DarkCard = Color(0xFF182138)

// What the Material names mean here:
//   primary: flare orange for text, dark enough to read
//   tertiary: ship light green (connected, verified)
//   error: ship light red
//   background: the page, surface: a card, surfaceVariant: a field
private val LightColors = lightColorScheme(
    primary = Color(0xFFBF3F0E), onPrimary = Color.White,
    tertiary = Color(0xFF0E7C6B), onTertiary = Color.White,
    error = Color(0xFFC0303A), onError = Color.White,
    background = LightPage, onBackground = LightInk,
    surface = Color.White, onSurface = LightInk,
    surfaceVariant = LightField, onSurfaceVariant = LightQuiet,
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color.White, surfaceContainer = Color.White,
    surfaceContainerHigh = Color.White, surfaceContainerHighest = LightField,
    secondaryContainer = LightField, onSecondaryContainer = LightInk,
    outline = LightQuiet, outlineVariant = LightField,
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFFFF8F66), onPrimary = Night,
    tertiary = Color(0xFF3FCFB4), onTertiary = Night,
    error = Color(0xFFFF7A80), onError = Night,
    background = DarkPage, onBackground = DarkInk,
    surface = DarkCard, onSurface = DarkInk,
    surfaceVariant = DarkField, onSurfaceVariant = DarkQuiet,
    surfaceContainerLowest = DarkCard, surfaceContainerLow = DarkCard, surfaceContainer = DarkCard,
    surfaceContainerHigh = DarkCard, surfaceContainerHighest = DarkField,
    secondaryContainer = DarkField, onSecondaryContainer = DarkInk,
    outline = DarkQuiet, outlineVariant = DarkField,
)

private val Type = Typography().run {
    /** Heavy letters for the few large titles. */
    fun TextStyle.display() = copy(fontWeight = FontWeight.Black, letterSpacing = 0.sp)
    copy(
        headlineLarge = headlineLarge.display(),
        headlineMedium = headlineMedium.display(),
        titleLarge = titleLarge.copy(fontWeight = FontWeight.Bold),
        titleMedium = titleMedium.copy(fontWeight = FontWeight.SemiBold),
    )
}

private val Corners = Shapes(
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(16.dp),
    large = RoundedCornerShape(20.dp),
    extraLarge = RoundedCornerShape(28.dp),
)

@Composable
fun FlareTheme(content: @Composable () -> Unit) {
    val colors = if (isSystemInDarkTheme()) DarkColors else LightColors
    MaterialTheme(colorScheme = colors, typography = Type, shapes = Corners, content = content)
}
