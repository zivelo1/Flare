package com.flare.mesh.ui.navigation

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.unit.dp
import com.flare.mesh.data.AppModel
import com.flare.mesh.data.FlareStore
import com.flare.mesh.ui.components.FlareMark
import com.flare.mesh.ui.lock.LockScreen
import com.flare.mesh.ui.onboarding.DataProblemScreen
import com.flare.mesh.ui.onboarding.OnboardingScreen
import com.flare.mesh.ui.theme.Sky

val LocalModel = staticCompositionLocalOf<AppModel> { error("there is no model here") }
val LocalStore = staticCompositionLocalOf<FlareStore> { error("the data is not open") }

/** Shows the part of the app that fits the state of the data. */
@Composable
fun Root(model: AppModel) = CompositionLocalProvider(LocalModel provides model) {
    when (val phase = model.phase) {
        AppModel.Phase.Opening -> Cover()
        AppModel.Phase.OldData -> DataProblemScreen(null)
        is AppModel.Phase.Broken -> DataProblemScreen(phase.problem)
        AppModel.Phase.Welcome -> OnboardingScreen()
        AppModel.Phase.Ready -> model.store?.let { store ->
            // The lock is a window over everything, also over open dialogs. So
            // the screen under it stays as it was, for example with half a text.
            // It is not drawn: otherwise it is visible for a moment.
            CompositionLocalProvider(LocalStore provides store) {
                Box(Modifier.fillMaxSize().background(Sky).drawWithContent { if (!model.locked) drawContent() }) {
                    FlareNavHost()
                }
            }
            if (model.locked) LockScreen()
        }
    }
}

@Composable
private fun Cover() = Box(Modifier.fillMaxSize().background(Sky), Alignment.Center) { FlareMark(170.dp) }
