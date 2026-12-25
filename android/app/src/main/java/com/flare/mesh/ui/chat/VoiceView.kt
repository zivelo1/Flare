package com.flare.mesh.ui.chat

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.flare.mesh.R
import com.flare.mesh.ui.navigation.LocalStore
import com.flare.mesh.ui.theme.Flare
import com.flare.mesh.util.Constants
import com.flare.mesh.util.VoicePlayer
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Plays a voice message. The app opens the sound file only when the user taps:
 * a file from another phone may be made to harm this one.
 */
@Composable
fun VoiceView(message: String) {
    val context = LocalContext.current
    val store = LocalStore.current
    val scope = rememberCoroutineScope()
    val player = remember { VoicePlayer() }
    var playing by remember { mutableStateOf(false) }
    var progress by remember { mutableFloatStateOf(0f) }
    fun stop() {
        player.stop()
        playing = false
    }
    DisposableEffect(Unit) { onDispose { player.stop() } }
    // Nobody may hear it when the app is locked or in the background.
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { stop() }
    LaunchedEffect(playing) {
        progress = 0f
        while (playing) {
            progress = player.progress
            delay(Constants.METER_MS)
        }
    }
    fun toggle() {
        if (playing) return stop()
        scope.launch {
            val data = store.media(message) ?: return@launch
            playing = player.play(data) { playing = false }
            if (!playing) store.notice = context.getString(R.string.voice_damaged)
        }
    }
    Row(
        Modifier.padding(end = 16.dp, top = 4.dp, bottom = 4.dp), Arrangement.spacedBy(4.dp),
        Alignment.CenterVertically,
    ) {
        IconButton(::toggle) {
            if (playing) Icon(Icons.Rounded.Stop, stringResource(R.string.stop))
            else Icon(Icons.Rounded.PlayArrow, stringResource(R.string.play))
        }
        Column(Modifier.width(140.dp), Arrangement.spacedBy(6.dp)) {
            Text(stringResource(R.string.voice_message), style = MaterialTheme.typography.bodyMedium)
            LinearProgressIndicator(
                { progress }, color = Flare, trackColor = LocalContentColor.current.copy(alpha = 0.25f),
                drawStopIndicator = {},
            )
        }
    }
}

/** How loud the recording is: bars from 0 to 1, the newest at the end. */
@Composable
fun Waveform(levels: List<Float>, modifier: Modifier = Modifier) {
    val color = LocalContentColor.current
    Canvas(modifier.height(28.dp)) {
        val step = size.width / Constants.WAVEFORM_BARS
        levels.forEachIndexed { index, level ->
            val tall = size.height * (0.15f + 0.85f * level)
            drawRoundRect(
                color, Offset(index * step, (size.height - tall) / 2), Size(step * 0.55f, tall),
                CornerRadius(step * 0.3f),
            )
        }
    }
}
