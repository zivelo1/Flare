package com.flare.mesh.ui.chat

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.activity.result.contract.ActivityResultContracts.TakePicture
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.PhotoCamera
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.flare.mesh.R
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.QuietButton
import com.flare.mesh.ui.navigation.LocalModel
import com.flare.mesh.ui.navigation.LocalStore
import com.flare.mesh.ui.theme.Flare
import com.flare.mesh.ui.theme.Night
import com.flare.mesh.util.Constants
import com.flare.mesh.util.Media
import com.flare.mesh.util.VoiceRecorder
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import timber.log.Timber
import uniffi.flare_core.MediaType
import uniffi.flare_core.maxMediaBytes

@Composable
fun MessageBar(
    draft: String,
    change: (String) -> Unit,
    allowsMedia: Boolean,
    sendText: () -> Unit,
    sendMedia: (MediaType, ByteArray) -> Unit,
) {
    val context = LocalContext.current
    val store = LocalStore.current
    val noRecording = stringResource(R.string.error_other)
    var recorder by remember { mutableStateOf<VoiceRecorder?>(null) }
    val record = withPermission(Manifest.permission.RECORD_AUDIO, R.string.no_microphone) {
        val new = VoiceRecorder(context)
        try {
            new.start()
            recorder = new
        } catch (e: IOException) {
            Timber.w(e, "cannot record")
            new.cancel()
            store.notice = noRecording
        } catch (e: RuntimeException) {
            // Android reports in this way that another app uses the
            // microphone, for example for a phone call.
            Timber.w(e, "cannot record")
            new.cancel()
            store.notice = noRecording
        }
    }
    // Other apps must not hear a recording, and it must not go on unseen.
    val drop = {
        recorder?.cancel()
        recorder = null
    }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { drop() }
    DisposableEffect(Unit) { onDispose { recorder?.cancel() } }

    Surface(color = MaterialTheme.colorScheme.surface) {
        Row(
            Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = 6.dp, vertical = 6.dp),
            Arrangement.spacedBy(2.dp), Alignment.Bottom,
        ) {
            val current = recorder
            if (current != null) {
                RecordingBar(current, drop) {
                    current.finish()?.let { sendMedia(MediaType.VOICE, it) }
                    recorder = null
                }
                return@Row
            }
            if (allowsMedia) PhotoButton { sendMedia(MediaType.IMAGE, it) }
            val field = MaterialTheme.colorScheme.surfaceVariant
            val clear = Color.Transparent
            TextField(
                draft, change, Modifier.weight(1f), maxLines = 5, shape = MaterialTheme.shapes.extraLarge,
                textStyle = LocalTextStyle.current.copy(textDirection = TextDirection.Content),
                placeholder = { Text(stringResource(R.string.message)) },
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                colors = TextFieldDefaults.colors(
                    focusedContainerColor = field, unfocusedContainerColor = field,
                    focusedIndicatorColor = clear, unfocusedIndicatorColor = clear,
                ),
            )
            if (allowsMedia && draft.isBlank()) {
                IconButton(record) { Icon(Icons.Rounded.Mic, stringResource(R.string.record)) }
            } else {
                SendButton(draft.isNotBlank(), sendText)
            }
        }
    }
}

@Composable
private fun SendButton(enabled: Boolean, onClick: () -> Unit) = FilledIconButton(
    onClick, enabled = enabled,
    colors = IconButtonDefaults.filledIconButtonColors(containerColor = Flare, contentColor = Night),
) { Icon(Icons.Rounded.ArrowUpward, stringResource(R.string.send)) }

@Composable
private fun RecordingBar(recorder: VoiceRecorder, drop: () -> Unit, send: () -> Unit) {
    val levels = remember { mutableStateListOf<Float>() }
    var elapsed by remember { mutableLongStateOf(0L) }
    LaunchedEffect(recorder) {
        // Android stops the recording at the limit. The user can still send it.
        while (elapsed < Constants.VOICE_MAX_MS) {
            elapsed = recorder.elapsedMs
            levels += recorder.level
            if (levels.size > Constants.WAVEFORM_BARS) levels.removeAt(0)
            delay(Constants.METER_MS)
        }
    }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        IconButton(drop) {
            Icon(Icons.Rounded.Delete, stringResource(R.string.delete), tint = MaterialTheme.colorScheme.error)
        }
        Waveform(levels, Modifier.weight(1f))
        Text("${elapsed / 1000} / ${Constants.VOICE_MAX_MS / 1000}", style = MaterialTheme.typography.titleMedium)
        SendButton(true, send)
    }
}

/** Takes a photo with the camera app, shows it, and gives the small version. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PhotoButton(send: (ByteArray) -> Unit) {
    val context = LocalContext.current
    val store = LocalStore.current
    val scope = rememberCoroutineScope()
    val damaged = stringResource(R.string.photo_damaged)
    var photo by remember { mutableStateOf<Bitmap?>(null) }
    val camera = rememberLauncherForActivityResult(TakePicture()) { taken ->
        scope.launch {
            photo = withContext(Dispatchers.IO) {
                val file = photoFile(context)
                try {
                    if (taken) Media.open(file) else null
                } finally {
                    // The file is not encrypted, so it must not stay.
                    file.delete()
                }
            }
            if (taken && photo == null) store.notice = damaged
        }
    }
    val take = withPermission(Manifest.permission.CAMERA, R.string.no_camera) {
        photoFile(context).parentFile?.mkdirs()
        store.openOther { camera.launch(photoUri(context)) }
    }
    IconButton(take) { Icon(Icons.Rounded.PhotoCamera, stringResource(R.string.take_photo)) }

    // A new window would open above the lock, for example after the camera.
    if (LocalModel.current.locked) return
    photo?.let { original ->
        var bytes by remember(original) { mutableStateOf<ByteArray?>(null) }
        var failed by remember(original) { mutableStateOf(false) }
        LaunchedEffect(original) {
            bytes = withContext(Dispatchers.Default) { Media.compress(original, maxMediaBytes().toInt()) }
            failed = bytes == null
        }
        val close = { photo = null }
        ModalBottomSheet(
            close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = MaterialTheme.colorScheme.background,
        ) {
            Column(
                Modifier.padding(start = 20.dp, end = 20.dp, bottom = 20.dp), Arrangement.spacedBy(16.dp),
                Alignment.CenterHorizontally,
            ) {
                val shown = remember(bytes) { (bytes?.let(Media::open) ?: original).asImageBitmap() }
                Image(shown, stringResource(R.string.photo), Modifier.sizeIn(maxHeight = 420.dp).clip(MaterialTheme.shapes.large))
                Text(
                    stringResource(if (failed) R.string.photo_too_large else R.string.photo_hint),
                    color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.bodySmall,
                )
                MainButton(stringResource(R.string.send_photo), enabled = bytes != null) {
                    close()
                    bytes?.let(send)
                }
                QuietButton(stringResource(R.string.cancel), onClick = close)
            }
        }
    }
}

private fun photoFile(context: Context) = File(File(context.cacheDir, Constants.PHOTO_FOLDER), "photo.jpg")

private fun photoUri(context: Context): Uri =
    FileProvider.getUriForFile(context, "${context.packageName}.files", photoFile(context))

/** Runs [work] with a permission. Asks for it first, and explains a "no". */
@Composable
fun withPermission(permission: String, refused: Int, work: () -> Unit): () -> Unit {
    val context = LocalContext.current
    val store = LocalStore.current
    val question = rememberLauncherForActivityResult(RequestPermission()) { allowed ->
        if (allowed) work() else store.notice = context.getString(refused)
    }
    return {
        if (ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED) work()
        else question.launch(permission)
    }
}
