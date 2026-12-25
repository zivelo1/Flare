package com.flare.mesh.ui.components

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.theme.Glow
import uniffi.flare_core.MessageStatus

/**
 * The way of a message, as light: a dot is a phone, the line is the way.
 *
 * `○` waits here, `●─` left this phone, `●─●` arrived, and it glows when read.
 */
@Composable
fun Trail(status: MessageStatus) {
    val title = stringResource(status.title)
    val colors = MaterialTheme.colorScheme
    val dark = colors.background.red < 0.5f
    val color = when (status) {
        // Yellow on white is too hard to see, so there the read trail is orange.
        MessageStatus.READ -> if (dark) Glow else colors.primary
        MessageStatus.FAILED -> colors.error
        else -> colors.onSurfaceVariant
    }
    val flip = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1f else 1f
    Canvas(Modifier.size(26.dp, 12.dp).semantics { contentDescription = title }) {
        val dot = 3.dp.toPx()
        val y = size.height / 2
        val (start, end) = Offset(dot + 1, y) to Offset(size.width - dot * 1.7f, y)
        scale(flip, 1f) {
            when (status) {
                MessageStatus.WAITING -> drawCircle(color, dot, end, style = Stroke(1.3.dp.toPx()))
                MessageStatus.FAILED -> drawPath(
                    Path().apply {
                        moveTo(end.x, y - dot * 1.5f)
                        lineTo(end.x + dot * 1.6f, y + dot * 1.3f)
                        lineTo(end.x - dot * 1.6f, y + dot * 1.3f)
                        close()
                    },
                    color,
                )
                else -> {
                    drawCircle(color, dot, start)
                    drawLine(color, start, end, 1.5.dp.toPx())
                    if (status == MessageStatus.READ) {
                        val halo = Brush.radialGradient(listOf(color.copy(alpha = 0.7f), color.copy(alpha = 0f)), end, dot * 2)
                        drawCircle(halo, dot * 2, end)
                    }
                    if (status != MessageStatus.SENT) drawCircle(color, dot, end)
                }
            }
        }
    }
}

@get:StringRes
val MessageStatus.title: Int
    get() = when (this) {
        MessageStatus.WAITING -> R.string.status_waiting
        MessageStatus.SENT -> R.string.status_sent
        MessageStatus.DELIVERED -> R.string.status_delivered
        MessageStatus.READ -> R.string.status_read
        MessageStatus.FAILED -> R.string.status_failed
    }
