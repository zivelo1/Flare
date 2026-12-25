package com.flare.mesh.ui.contacts

import android.Manifest
import android.content.ClipboardManager
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color.BLACK
import android.graphics.Color.WHITE
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.Phone
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.TextFields
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.flare.mesh.R
import com.flare.mesh.data.FlareStore
import com.flare.mesh.ui.chat.withPermission
import com.flare.mesh.ui.components.Avatar
import com.flare.mesh.ui.components.BackButton
import com.flare.mesh.ui.components.Line
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.components.QuietButton
import com.flare.mesh.ui.components.card
import com.flare.mesh.ui.navigation.LocalStore
import com.flare.mesh.ui.navigation.Routes
import com.flare.mesh.ui.theme.Glow
import com.flare.mesh.ui.theme.Sky
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel
import com.journeyapps.barcodescanner.BarcodeView
import com.journeyapps.barcodescanner.DefaultDecoderFactory

/** All ways to add a person. The safest one, scanning, is first. */
@Composable
fun FindContactScreen(go: (String) -> Unit, back: () -> Unit) {
    val context = LocalContext.current
    val store = LocalStore.current
    var invite by remember { mutableStateOf("") }
    LaunchedEffect(Unit) { invite = store.call { it.myInvite() }.orEmpty() }
    val scan = withPermission(Manifest.permission.CAMERA, R.string.no_camera) { go(Routes.SCAN) }
    Page(stringResource(R.string.add_person), back) {
        item { MyCode(invite, store.state.name) }
        item { MainButton(stringResource(R.string.scan_code), onClick = scan) }
        card {
            Line(stringResource(R.string.send_invite), icon = Icons.Rounded.Share, note = stringResource(R.string.send_invite_note)) {
                if (invite.isNotEmpty()) {
                    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, invite)
                    context.startActivity(Intent.createChooser(send, null))
                }
            }
            Line(stringResource(R.string.paste_invite), icon = Icons.Rounded.ContentPaste, note = stringResource(R.string.paste_invite_note)) {
                val copied = context.getSystemService(ClipboardManager::class.java).primaryClip
                val text = copied?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)
                store.openInvite(text?.toString().orEmpty(), inPerson = false)
            }
            Line(stringResource(R.string.use_phrase), icon = Icons.Rounded.TextFields, note = stringResource(R.string.use_phrase_note)) {
                go(Routes.PHRASE)
            }
            Line(stringResource(R.string.use_phones), icon = Icons.Rounded.Phone, note = stringResource(R.string.use_phones_note)) {
                go(Routes.PHONE)
            }
        }
    }
}

/** Your code. A phone that scans it can add you without a request. */
@Composable
private fun MyCode(invite: String, name: String) = Column(
    Modifier.fillMaxWidth().background(Sky, MaterialTheme.shapes.extraLarge).padding(24.dp),
    Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally,
) {
    val frame = Modifier.widthIn(max = 280.dp).aspectRatio(1f).background(Color.White, RoundedCornerShape(18.dp)).padding(14.dp)
    if (invite.isEmpty()) {
        Spacer(frame)
    } else {
        val code = remember(invite) { qrCode(invite).asImageBitmap() }
        Image(code, stringResource(R.string.your_code), frame.fillMaxSize(), filterQuality = FilterQuality.None)
    }
    Text(name, color = Color.White, style = MaterialTheme.typography.titleMedium)
    Text(
        stringResource(R.string.your_code_note), color = Color.White.copy(alpha = 0.75f), textAlign = TextAlign.Center,
        style = MaterialTheme.typography.bodySmall,
    )
}

/** One pixel for each square of the code. The screen makes it larger. */
private fun qrCode(text: String): Bitmap {
    val hints = mapOf(EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.M, EncodeHintType.MARGIN to 0)
    val squares = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, 0, 0, hints)
    val pixels = IntArray(squares.width * squares.height) {
        if (squares[it % squares.width, it / squares.width]) BLACK else WHITE
    }
    return Bitmap.createBitmap(pixels, squares.width, squares.height, Bitmap.Config.ARGB_8888)
}

@Composable
fun QrScannerScreen(back: () -> Unit) {
    val context = LocalContext.current
    val store = LocalStore.current
    val camera = remember {
        BarcodeView(context).apply { decoderFactory = DefaultDecoderFactory(listOf(BarcodeFormat.QR_CODE)) }
    }
    LifecycleResumeEffect(Unit) {
        camera.decodeSingle { result ->
            back()
            store.openInvite(result.text, inPerson = true)
        }
        camera.resume()
        onPauseOrDispose { camera.pause() }
    }
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        AndroidView({ camera }, Modifier.fillMaxSize())
        Box(Modifier.align(Alignment.Center).size(250.dp).border(3.dp, Glow, MaterialTheme.shapes.extraLarge))
        val pill = Modifier.background(Color.Black.copy(alpha = 0.6f), MaterialTheme.shapes.large)
        Box(Modifier.statusBarsPadding().padding(8.dp).then(pill)) {
            CompositionLocalProvider(LocalContentColor provides Color.White) { BackButton(back) }
        }
        Text(
            stringResource(R.string.scan_hint),
            Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(24.dp).then(pill).padding(14.dp),
            color = Color.White, textAlign = TextAlign.Center,
        )
    }
}

/** Asks before a person is added, also when the invite came from a link. */
@Composable
fun AddInviteScreen(invite: FlareStore.OpenedInvite, write: (String) -> Unit, close: () -> Unit) {
    val store = LocalStore.current
    val person = invite.preview
    BackHandler(onBack = close)
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(
            Modifier.safeDrawingPadding().padding(24.dp), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.weight(1f), Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
                Alignment.CenterHorizontally,
            ) {
                Avatar(person.id, person.name, size = 96.dp)
                Text(
                    person.name.ifEmpty { stringResource(R.string.no_name) }, textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.headlineMedium,
                )
                val text = when {
                    person.alreadyAContact -> R.string.invite_known
                    invite.inPerson -> R.string.invite_scanned
                    else -> R.string.invite_sent
                }
                Text(
                    stringResource(text), color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
            }
            // A second scan makes a known person verified.
            MainButton(stringResource(R.string.add), enabled = invite.inPerson || !person.alreadyAContact) {
                store.act({ it.addContact(invite.link, invite.inPerson) }) {
                    close()
                    write(it.id)
                }
            }
            QuietButton(stringResource(R.string.cancel), onClick = close)
        }
    }
}
