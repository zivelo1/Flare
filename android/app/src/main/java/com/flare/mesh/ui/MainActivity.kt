package com.flare.mesh.ui

import android.content.Intent
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import com.flare.mesh.BuildConfig
import com.flare.mesh.FlareApplication
import com.flare.mesh.service.Notifications
import com.flare.mesh.ui.navigation.Root
import com.flare.mesh.ui.theme.FlareTheme
import com.flare.mesh.util.Media

class MainActivity : AppCompatActivity() {
    private val model get() = (application as FlareApplication).model

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // No screenshots, and no picture of the chats in the list of recent
        // apps. A debug build allows them, for tests.
        if (!BuildConfig.DEBUG) {
            window.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
        }
        enableEdgeToEdge()
        model.open()
        if (savedInstanceState == null) {
            // Android may have ended the app before it could delete these.
            Media.deleteTemporary(this)
            openLink(intent)
        }
        setContent { FlareTheme { Root(model) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        openLink(intent)
    }

    override fun onStart() {
        super.onStart()
        model.visibilityChanged(true)
        Notifications.clear(this)
    }

    override fun onStop() {
        super.onStop()
        // Turning the phone also stops the activity for a moment.
        if (!isChangingConfigurations) model.visibilityChanged(false)
    }

    private fun openLink(intent: Intent) {
        if (intent.action == Intent.ACTION_VIEW) intent.dataString?.let(model::openLink)
    }
}
