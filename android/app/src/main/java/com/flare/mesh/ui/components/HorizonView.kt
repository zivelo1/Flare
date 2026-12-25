package com.flare.mesh.ui.components

import android.provider.Settings
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.theme.Flare
import com.flare.mesh.ui.theme.Glow
import com.flare.mesh.ui.theme.NightSea
import com.flare.mesh.ui.theme.Sky
import kotlin.math.sin
import kotlinx.coroutines.delay

/** More lights than this only make the picture unclear. */
private const val MOST_LIGHTS = 9

private const val PICTURE_MS = 50L

/** The sky takes this part of the height. */
private const val SKY = 0.42f

/** The light on the water needs this much room above the text. */
private val WATER = 28.dp

/**
 * The sea at night. Your flare is in the middle, and each light on the horizon
 * is one phone in range. The place of a light has no meaning: Flare does not
 * know where the other phones are.
 *
 * A [decoration] is only a picture: its number is not real, so no text says it.
 */
@Composable
fun HorizonView(phones: Int, modifier: Modifier = Modifier, height: Dp = 148.dp, decoration: Boolean = false) {
    val context = LocalContext.current
    // The user can switch off animations in the settings of the phone.
    val still = remember {
        Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    }
    var seconds by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(still) {
        if (still) return@LaunchedEffect
        val start = withFrameMillis { it }
        while (true) {
            withFrameMillis { seconds = (it - start) / 1000f }
            // The light changes slowly. Fewer pictures save the battery.
            delay(PICTURE_MS)
        }
    }
    val shape = RoundedCornerShape(24.dp)
    Box(
        // On a dark page the sea has the colour of the page, so the card has a border.
        modifier.fillMaxWidth().heightIn(min = height).clip(shape).background(Sky)
            .border(1.dp, Color.White.copy(alpha = 0.1f), shape)
            .semantics(mergeDescendants = true) {},
    ) {
        Canvas(Modifier.matchParentSize()) { drawSea(height.toPx(), phones, seconds, still) }
        if (decoration) return@Box
        val text = PaddingValues(start = 16.dp, top = height * SKY + WATER, end = 16.dp, bottom = 16.dp)
        Column(Modifier.align(Alignment.BottomStart).padding(text)) {
            val title = if (phones == 0) stringResource(R.string.no_phones)
            else pluralStringResource(R.plurals.phones, phones, phones)
            Text(title, color = Color.White, style = MaterialTheme.typography.titleMedium)
            if (phones == 0) {
                Text(
                    stringResource(R.string.no_phones_hint),
                    color = Color.White.copy(alpha = 0.75f), style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}

private fun DrawScope.drawSea(height: Float, phones: Int, time: Float, still: Boolean) {
    val horizon = height * SKY
    drawRect(
        Brush.verticalGradient(listOf(NightSea.copy(alpha = 0.75f), NightSea), horizon, size.height),
        topLeft = Offset(0f, horizon), size = Size(size.width, size.height - horizon),
    )
    // Your flare, slowly brighter and darker.
    val pulse = if (still) 0.85f else 0.8f + 0.2f * sin(time * 1.3f)
    val flare = Offset(size.width * 0.5f, height * 0.24f)
    drawLight(flare, 4.5.dp.toPx(), 46.dp.toPx(), Flare, pulse)
    drawReflection(flare.x, horizon, 26.dp.toPx(), Flare, pulse * 0.6f)
    for (index in 0 until phones.coerceAtMost(MOST_LIGHTS)) {
        // The golden ratio keeps the lights apart.
        val x = size.width * (0.06f + 0.88f * ((index + 1) * 0.618f % 1f))
        val shine = if (still) 0.9f else 0.75f + 0.25f * sin(time * 1.9f + index * 1.7f)
        drawLight(Offset(x, horizon - 1.dp.toPx()), 2.8.dp.toPx(), 15.dp.toPx(), Glow, shine)
        drawReflection(x, horizon, 8.dp.toPx(), Glow, shine * 0.5f)
    }
}

private fun DrawScope.drawLight(at: Offset, radius: Float, glow: Float, color: Color, strength: Float) {
    val halo = Brush.radialGradient(listOf(color.copy(alpha = 0.55f * strength), color.copy(alpha = 0f)), at, glow)
    drawCircle(halo, glow, at)
    drawCircle(Color.White.copy(alpha = 0.7f + 0.3f * strength), radius, at)
}

private fun DrawScope.drawReflection(x: Float, horizon: Float, width: Float, color: Color, strength: Float) {
    val thick = 1.4.dp.toPx()
    for (step in 0 until 4) {
        val wide = width * (1 - step * 0.2f)
        drawRoundRect(
            color.copy(alpha = strength * (1 - step * 0.22f)),
            topLeft = Offset(x - wide / 2, horizon + (5 + step * 6).dp.toPx()),
            size = Size(wide, thick), cornerRadius = CornerRadius(thick / 2),
        )
    }
}

/** The mark of Flare: a signal flare that bends into an "f". */
@Composable
fun FlareMark(size: Dp) = Image(painterResource(R.drawable.ic_flare_foreground), null, Modifier.size(size))
