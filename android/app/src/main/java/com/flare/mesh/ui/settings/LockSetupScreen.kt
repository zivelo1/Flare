package com.flare.mesh.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.fragment.app.FragmentActivity
import com.flare.mesh.R
import com.flare.mesh.ui.components.Field
import com.flare.mesh.ui.components.Line
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.Note
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.components.SwitchLine
import com.flare.mesh.ui.components.card
import com.flare.mesh.ui.lock.hasBiometrics
import com.flare.mesh.ui.navigation.LocalModel
import com.flare.mesh.util.Constants
import kotlinx.coroutines.launch

/** One code opens Flare. If the user wants, a second one erases everything. */
@Composable
fun LockSetupScreen(back: () -> Unit) {
    if (LocalModel.current.lock == null) Setup(back) else Active(back)
}

@Composable
private fun Active(back: () -> Unit) {
    val model = LocalModel.current
    val note = stringResource(R.string.lock_active_note)
    Page(stringResource(R.string.app_lock), back) {
        card(note = note) {
            Line(stringResource(R.string.lock_is_on), icon = Icons.Rounded.Lock)
            Line(stringResource(R.string.lock_now), onClick = model::lockNow)
            Line(stringResource(R.string.lock_off), color = MaterialTheme.colorScheme.error, onClick = model::removeLock)
        }
    }
}

@Composable
private fun Setup(back: () -> Unit) {
    val model = LocalModel.current
    val scope = rememberCoroutineScope()
    val activity = LocalContext.current as FragmentActivity
    var unlock by remember { mutableStateOf("") }
    var unlockAgain by remember { mutableStateOf("") }
    var canErase by remember { mutableStateOf(false) }
    var erase by remember { mutableStateOf("") }
    var again by remember { mutableStateOf("") }
    var biometrics by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    val least = Constants.MIN_CODE_LENGTH
    val mistake = when {
        unlock.length < least || canErase && erase.length < least -> stringResource(R.string.code_short, least)
        unlock != unlockAgain -> stringResource(R.string.unlock_codes_differ)
        !canErase -> null
        erase != again -> stringResource(R.string.codes_differ)
        unlock == erase -> stringResource(R.string.codes_same)
        else -> null
    }
    Page(stringResource(R.string.app_lock), back) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                CodeField(unlock, R.string.unlock_code) { unlock = it }
                CodeField(unlockAgain, R.string.unlock_code_again) { unlockAgain = it }
                Note(stringResource(R.string.unlock_code_note, least))
            }
        }
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SwitchLine(stringResource(R.string.erase_code_add), canErase) { canErase = it }
                if (canErase) {
                    CodeField(erase, R.string.erase_code) { erase = it }
                    CodeField(again, R.string.erase_code_again) { again = it }
                }
                Note(stringResource(R.string.erase_code_note))
            }
        }
        if (hasBiometrics(activity)) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SwitchLine(stringResource(R.string.biometrics), biometrics) { biometrics = it }
                    Note(stringResource(R.string.biometrics_note))
                }
            }
        }
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val text = if (saving) R.string.saving else R.string.lock_on
                MainButton(stringResource(text), enabled = mistake == null && !saving) {
                    saving = true
                    scope.launch {
                        model.setLock(unlock, erase.takeIf { canErase }, biometrics)
                        saving = false
                    }
                }
                if (mistake != null) Note(mistake)
            }
        }
    }
}

@Composable
private fun CodeField(value: String, label: Int, change: (String) -> Unit) = Field(
    value, stringResource(label), keyboard = KeyboardOptions(keyboardType = KeyboardType.Password),
    hidden = PasswordVisualTransformation(), change = change,
)
