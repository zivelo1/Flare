package com.flare.mesh.ui.settings

import android.content.Context
import android.content.Intent
import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import com.flare.mesh.BuildConfig
import com.flare.mesh.R
import com.flare.mesh.ui.components.Line
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.components.card
import com.flare.mesh.ui.navigation.LocalStore
import com.flare.mesh.util.Constants
import java.io.File
import java.io.IOException
import java.security.DigestInputStream
import java.security.MessageDigest
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import timber.log.Timber

/** Gives the app itself to another phone, without internet. */
@Composable
fun ShareAppScreen(back: () -> Unit) {
    val context = LocalContext.current
    val store = LocalStore.current
    val scope = rememberCoroutineScope()
    val app = remember { File(context.applicationInfo.sourceDir) }
    var hash by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { hash = withContext(Dispatchers.IO) { sha256(app) } }
    val failed = stringResource(R.string.error_storage)
    val hashNote = stringResource(R.string.file_hash_note)
    fun give(make: (Context, File) -> File) {
        busy = true
        scope.launch {
            try {
                val file = withContext(Dispatchers.IO) { make(context, app) }
                send(context, file)
            } catch (e: IOException) {
                Timber.w(e, "cannot copy the app file")
                store.notice = failed
            }
            busy = false
        }
    }
    Page(stringResource(R.string.share_app), back) {
        card {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
                for (step in listOf(R.string.share_step_1, R.string.share_step_2, R.string.share_step_3)) {
                    Text(stringResource(step))
                }
            }
        }
        item {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                MainButton(stringResource(R.string.send_app_wifi), enabled = !busy) { give(::copyApp) }
                MainButton(stringResource(R.string.send_app_bluetooth), enabled = !busy) { give(::zipApp) }
            }
        }
        card(R.string.file_hash, hashNote) {
            Line(stringResource(R.string.version), value = BuildConfig.VERSION_NAME)
            Line(stringResource(R.string.size), value = Formatter.formatShortFileSize(context, app.length()))
            SelectionContainer { Text(hash.chunked(8).joinToString(" "), Modifier.padding(16.dp), fontFamily = FontFamily.Monospace) }
        }
    }
}

private fun name(ending: String) = "Flare-${BuildConfig.VERSION_NAME}.$ending"

/** An empty folder for the file. Other apps can read only what is in it. */
private fun shareFolder(context: Context): File {
    val folder = File(context.cacheDir, Constants.SHARE_FOLDER)
    if (!folder.deleteRecursively() || !folder.mkdirs()) throw IOException("cannot empty the share folder")
    return folder
}

private fun copyApp(context: Context, app: File) = app.copyTo(File(shareFolder(context), name("apk")))

/** Android's own Bluetooth receiver refuses an app file, but it takes a ZIP file. */
private fun zipApp(context: Context, app: File): File {
    val zip = File(shareFolder(context), name("zip"))
    ZipOutputStream(zip.outputStream()).use { out ->
        out.putNextEntry(ZipEntry(name("apk")))
        app.inputStream().use { it.copyTo(out) }
        out.closeEntry()
    }
    return zip
}

private fun send(context: Context, file: File) {
    val address = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
    val send = Intent(Intent.ACTION_SEND).setType(context.contentResolver.getType(address))
        .putExtra(Intent.EXTRA_STREAM, address)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    context.startActivity(Intent.createChooser(send, null))
}

private fun sha256(file: File): String {
    val digest = MessageDigest.getInstance("SHA-256")
    DigestInputStream(file.inputStream(), digest).use { input ->
        val buffer = ByteArray(1 shl 16)
        while (input.read(buffer) >= 0) Unit
    }
    return digest.digest().joinToString("") { "%02x".format(it) }
}
