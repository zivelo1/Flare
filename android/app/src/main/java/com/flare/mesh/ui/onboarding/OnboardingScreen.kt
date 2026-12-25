package com.flare.mesh.ui.onboarding

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.components.Confirm
import com.flare.mesh.ui.components.Field
import com.flare.mesh.ui.components.HorizonView
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.QuietButton
import com.flare.mesh.ui.navigation.LocalModel
import kotlinx.coroutines.launch

private val LARGEST_PICTURE = 260.dp
private val SMALLEST_PICTURE = 90.dp

/** Three steps: what Flare does, what it cannot do, and your name. */
@Composable
fun OnboardingScreen() {
    val model = LocalModel.current
    val scope = rememberCoroutineScope()
    var step by rememberSaveable { mutableIntStateOf(0) }
    var name by rememberSaveable { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    BackHandler(step > 0) { step-- }
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.safeDrawingPadding().padding(20.dp), Arrangement.spacedBy(20.dp)) {
            Column(Modifier.weight(1f), Arrangement.spacedBy(20.dp)) {
                // The text comes first. The picture gets the space that is left,
                // so a small phone shows the field above the keyboard.
                BoxWithConstraints(Modifier.weight(1f, fill = false)) {
                    if (maxHeight >= SMALLEST_PICTURE) {
                        HorizonView(phones = step * 3, height = minOf(maxHeight, LARGEST_PICTURE), decoration = true)
                    }
                }
                Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(20.dp)) {
                    val (title, text) = when (step) {
                        0 -> R.string.welcome_title to R.string.welcome_text
                        1 -> R.string.limits_title to R.string.limits_text
                        else -> R.string.name_title to R.string.name_text
                    }
                    Text(stringResource(title), style = MaterialTheme.typography.headlineMedium)
                    Text(
                        stringResource(text), color = MaterialTheme.colorScheme.onSurfaceVariant,
                        style = MaterialTheme.typography.bodyLarge,
                    )
                    if (step == 2) {
                        val keyboard = KeyboardOptions(capitalization = KeyboardCapitalization.Words)
                        Field(name, stringResource(R.string.name), keyboard = keyboard) { name = it }
                    }
                }
            }
            MainButton(
                stringResource(if (step < 2) R.string.next else R.string.start),
                enabled = !saving && (step < 2 || name.isNotBlank()),
            ) {
                if (step < 2) {
                    step++
                } else {
                    saving = true
                    scope.launch {
                        model.finishWelcome(name)
                        saving = false
                    }
                }
            }
        }
    }
}

/**
 * The data cannot be opened. The user decides what happens; the app never
 * deletes anything alone. Null: the data is from a version before 2.0.
 */
@Composable
fun DataProblemScreen(problem: String?) {
    val model = LocalModel.current
    var asks by remember { mutableStateOf(false) }
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.safeDrawingPadding().padding(24.dp), Arrangement.spacedBy(16.dp)) {
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), Arrangement.spacedBy(16.dp)) {
                Spacer(Modifier.padding(top = 48.dp))
                val title = if (problem == null) R.string.old_data_title else R.string.broken_title
                Text(stringResource(title), style = MaterialTheme.typography.headlineMedium)
                if (problem == null) {
                    Text(stringResource(R.string.old_data_text))
                    Text(stringResource(R.string.old_data_action))
                } else {
                    Text(stringResource(R.string.broken_text))
                    Text(
                        problem, color = MaterialTheme.colorScheme.onSurfaceVariant, fontFamily = FontFamily.Monospace,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
            if (problem != null) MainButton(stringResource(R.string.try_again), onClick = model::open)
            QuietButton(stringResource(R.string.erase_and_start), color = MaterialTheme.colorScheme.error) { asks = true }
        }
    }
    if (asks) {
        Confirm(
            stringResource(R.string.erase_title), stringResource(R.string.erase_text),
            stringResource(R.string.erase_action), { asks = false }, model::eraseEverything,
        )
    }
}
