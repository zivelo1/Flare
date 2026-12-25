package com.flare.mesh.ui.lock

import android.os.SystemClock
import android.view.WindowManager.LayoutParams
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_STRONG
import androidx.biometric.BiometricPrompt
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.fragment.app.FragmentActivity
import com.flare.mesh.R
import com.flare.mesh.data.AppLock
import com.flare.mesh.ui.components.FlareMark
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.navigation.LocalModel
import com.flare.mesh.ui.theme.Glow
import com.flare.mesh.ui.theme.Sky
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** A window over the whole app, until a code or a finger opens it. */
@Composable
fun LockScreen() {
    val activity = LocalContext.current as FragmentActivity
    val properties = DialogProperties(
        dismissOnClickOutside = false, usePlatformDefaultWidth = false, decorFitsSystemWindows = false,
    )
    Dialog(onDismissRequest = { activity.moveTaskToBack(true) }, properties) {
        val window = (LocalView.current.parent as DialogWindowProvider).window
        SideEffect {
            // Dialogs make everything behind them darker, also the status bar.
            window.setDimAmount(0f)
            window.setLayout(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT)
            WindowCompat.getInsetsController(window, window.decorView).isAppearanceLightStatusBars = false
        }
        LockContent(activity)
    }
}

@Composable
private fun LockContent(activity: FragmentActivity) {
    val model = LocalModel.current
    val scope = rememberCoroutineScope()
    var code by remember { mutableStateOf("") }
    var wrong by remember { mutableStateOf(false) }
    var checking by remember { mutableStateOf(false) }
    var now by remember { mutableLongStateOf(SystemClock.elapsedRealtime()) }
    LaunchedEffect(Unit) {
        while (true) {
            now = SystemClock.elapsedRealtime()
            delay(500)
        }
    }
    val wait = ((model.lock?.blockedUntil ?: 0) - now).coerceAtLeast(0)
    val biometrics = model.lock?.biometrics == true && hasBiometrics(activity)
    val field = remember { FocusRequester() }
    LaunchedEffect(biometrics) { if (biometrics) scan(activity, model::unlock) else field.requestFocus() }

    fun enter() {
        // Also during the wait: the erase code always works.
        if (code.isEmpty() || checking) return
        checking = true
        scope.launch {
            val answer = model.enter(code)
            code = ""
            wrong = answer == AppLock.Answer.WRONG
            checking = false
        }
    }

    Column(
        Modifier.fillMaxSize().background(Sky).systemBarsPadding().imePadding().padding(28.dp),
        Arrangement.spacedBy(20.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        FlareMark(170.dp)
        val back = Color.White.copy(alpha = 0.12f)
        val clear = Color.Transparent
        TextField(
            code, { code = it }, Modifier.fillMaxWidth().focusRequester(field), singleLine = true, shape = MaterialTheme.shapes.medium,
            label = { Text(stringResource(R.string.lock_code)) },
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions { enter() },
            textStyle = MaterialTheme.typography.titleLarge.copy(textAlign = TextAlign.Center),
            colors = TextFieldDefaults.colors(
                focusedContainerColor = back, unfocusedContainerColor = back,
                focusedTextColor = Color.White, unfocusedTextColor = Color.White,
                focusedLabelColor = Color.White, unfocusedLabelColor = Color.White, cursorColor = Color.White,
                focusedIndicatorColor = clear, unfocusedIndicatorColor = clear,
            ),
        )
        val message = when {
            wait > 0 -> stringResource(R.string.lock_wait, wait / 1000 + 1)
            wrong -> stringResource(R.string.lock_wrong)
            else -> ""
        }
        Text(message, color = Glow, textAlign = TextAlign.Center)
        MainButton(
            stringResource(if (checking) R.string.lock_checking else R.string.lock_open),
            enabled = code.isNotEmpty() && !checking, onClick = ::enter,
        )
        if (biometrics) {
            TextButton({ scan(activity, model::unlock) }) {
                Text(stringResource(R.string.lock_biometrics), color = Color.White)
            }
        }
    }
}

fun hasBiometrics(activity: FragmentActivity) =
    BiometricManager.from(activity).canAuthenticate(BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS

private fun scan(activity: FragmentActivity, open: () -> Unit) {
    val answer = object : BiometricPrompt.AuthenticationCallback() {
        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = open()
    }
    // No fallback to the phone's own code: the lock has its own codes.
    val question = BiometricPrompt.PromptInfo.Builder()
        .setTitle(activity.getString(R.string.lock_title))
        .setNegativeButtonText(activity.getString(R.string.lock_use_code))
        .setAllowedAuthenticators(BIOMETRIC_STRONG)
        .build()
    BiometricPrompt(activity, ContextCompat.getMainExecutor(activity), answer).authenticate(question)
}
