package com.flare.mesh.ui.settings

import android.content.Intent
import android.net.Uri
import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.content.edit
import androidx.core.os.LocaleListCompat
import com.flare.mesh.BuildConfig
import com.flare.mesh.R
import com.flare.mesh.ui.components.Confirm
import com.flare.mesh.ui.components.Field
import com.flare.mesh.ui.components.Line
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.components.SwitchLine
import com.flare.mesh.ui.components.card
import com.flare.mesh.ui.navigation.LocalModel
import com.flare.mesh.ui.navigation.LocalStore
import com.flare.mesh.ui.navigation.Routes
import com.flare.mesh.util.Constants

private val Themes = listOf(
    AppCompatDelegate.MODE_NIGHT_FOLLOW_SYSTEM to R.string.like_phone,
    AppCompatDelegate.MODE_NIGHT_NO to R.string.theme_light,
    AppCompatDelegate.MODE_NIGHT_YES to R.string.theme_dark,
)

@Composable
fun SettingsScreen(go: (String) -> Unit, back: () -> Unit) {
    val context = LocalContext.current
    val model = LocalModel.current
    val store = LocalStore.current
    val settings = model.settings
    var asksName by remember { mutableStateOf(false) }
    var asksTheme by remember { mutableStateOf(false) }
    var asksLanguage by remember { mutableStateOf(false) }
    var erases by remember { mutableStateOf(false) }
    var receipts by remember { mutableStateOf(settings.getBoolean(Constants.SETTING_READ_RECEIPTS, false)) }
    var saver by remember { mutableStateOf(settings.getBoolean(Constants.SETTING_BATTERY_SAVER, false)) }
    val theme = settings.getInt(Constants.SETTING_THEME, AppCompatDelegate.MODE_NIGHT_FOLLOW_SYSTEM)
    val language = AppCompatDelegate.getApplicationLocales().toLanguageTags()

    val nameNote = stringResource(R.string.your_name_note)
    val saverNote = stringResource(R.string.save_battery_note)
    val aboutNote = stringResource(R.string.about_note)
    val invitesCancelled = stringResource(R.string.invites_cancelled)
    Page(stringResource(R.string.settings), back) {
        card(note = nameNote) {
            Line(stringResource(R.string.your_name), value = store.state.name) { asksName = true }
        }
        card(R.string.privacy) {
            val state = if (model.lock == null) R.string.off else R.string.on
            Line(stringResource(R.string.app_lock), value = stringResource(state)) { go(Routes.LOCK) }
            SwitchLine(stringResource(R.string.read_receipts), receipts) {
                receipts = it
                settings.edit { putBoolean(Constants.SETTING_READ_RECEIPTS, it) }
            }
            Line(stringResource(R.string.cancel_invites)) {
                store.act({ it.resetInvites() }) { store.notice = invitesCancelled }
            }
        }
        card(note = saverNote) {
            SwitchLine(stringResource(R.string.save_battery), saver) { on ->
                saver = on
                settings.edit { putBoolean(Constants.SETTING_BATTERY_SAVER, on) }
                store.act({ it.setBatterySaver(on) })
            }
        }
        card(R.string.display) {
            Line(stringResource(R.string.theme), value = stringResource(Themes.first { it.first == theme }.second)) {
                asksTheme = true
            }
            Line(stringResource(R.string.language), value = languageName(language)) { asksLanguage = true }
        }
        card(R.string.about, aboutNote) {
            Line(stringResource(R.string.share_app)) { go(Routes.SHARE_APP) }
            Line(stringResource(R.string.version), value = BuildConfig.VERSION_NAME)
            Line(stringResource(R.string.source_code)) {
                store.openOther { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(Constants.SOURCE_URL))) }
            }
            Line(stringResource(R.string.licences)) { go(Routes.LICENCES) }
        }
        card {
            Line(stringResource(R.string.erase_all), color = MaterialTheme.colorScheme.error) { erases = true }
        }
    }

    if (asksName) {
        AskName(store.state.name, { asksName = false }) { name -> store.act({ it.setMyName(name) }) }
    }
    if (asksTheme) {
        val choices = Themes.map { it.first to stringResource(it.second) }
        Choose(R.string.theme, choices, theme, { asksTheme = false }) {
            settings.edit { putInt(Constants.SETTING_THEME, it) }
            AppCompatDelegate.setDefaultNightMode(it)
        }
    }
    if (asksLanguage) {
        val choices = Constants.LANGUAGES.map { it.first to languageName(it.first) }
        val current = Constants.LANGUAGES.firstOrNull { it.first == language }?.first.orEmpty()
        Choose(R.string.language, choices, current, { asksLanguage = false }) {
            AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(it))
        }
    }
    if (erases) {
        Confirm(
            stringResource(R.string.erase_title), stringResource(R.string.erase_text),
            stringResource(R.string.erase_action), { erases = false }, model::eraseEverything,
        )
    }
}

@Composable
private fun languageName(code: String) =
    Constants.LANGUAGES.firstOrNull { it.first == code && code.isNotEmpty() }?.second ?: stringResource(R.string.like_phone)

@Composable
private fun AskName(current: String, close: () -> Unit, save: (String) -> Unit) {
    var name by remember { mutableStateOf(current) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text(stringResource(R.string.your_name)) },
        text = { Field(name, stringResource(R.string.name)) { name = it } },
        confirmButton = {
            TextButton({
                close()
                save(name.trim())
            }, enabled = name.isNotBlank()) { Text(stringResource(R.string.save)) }
        },
        dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
    )
}

@Composable
private fun <T> Choose(title: Int, choices: List<Pair<T, String>>, current: T, close: () -> Unit, choose: (T) -> Unit) =
    AlertDialog(
        onDismissRequest = close,
        title = { Text(stringResource(title)) },
        text = {
            LazyColumn {
                items(choices) { (value, name) ->
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 48.dp).selectable(value == current, role = Role.RadioButton) {
                            close()
                            choose(value)
                        },
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        RadioButton(value == current, onClick = null, Modifier.padding(end = 12.dp))
                        Text(name, style = MaterialTheme.typography.bodyLarge)
                    }
                }
            }
        },
        confirmButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
    )

@Composable
fun LicencesScreen(back: () -> Unit) = Page(stringResource(R.string.licences), back) {
    // Licence texts stay in English: a translation has no legal force.
    card { Text(LICENCES, Modifier.padding(16.dp), style = MaterialTheme.typography.bodyMedium) }
}

private const val LICENCES = """Flare is free software under the GNU General Public License, version 3.

It uses libsignal by Signal Messenger, LLC, under the GNU Affero General Public License, version 3. Flare is not connected with Signal and is not approved by Signal.

Other parts: SQLCipher (BSD), OpenSSL (Apache 2.0), UniFFI (MPL 2.0), JNA (Apache 2.0), ZXing (Apache 2.0), AndroidX and Jetpack Compose (Apache 2.0), Kotlin (Apache 2.0), Timber (Apache 2.0), and Rust libraries under the MIT, Apache 2.0 and BSD licences.

You may use, study, share and change this app. The complete source code is at github.com/zivelo1/Flare. There is no warranty."""
