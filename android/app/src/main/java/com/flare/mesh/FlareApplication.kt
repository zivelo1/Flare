package com.flare.mesh

import android.app.Application
import androidx.appcompat.app.AppCompatDelegate
import com.flare.mesh.data.AppModel
import com.flare.mesh.service.Notifications
import com.flare.mesh.util.Constants
import timber.log.Timber

class FlareApplication : Application() {
    /** One for the whole app: the screens and the background service share it. */
    val model by lazy { AppModel(this) }

    override fun onCreate() {
        super.onCreate()
        // A release build writes no log at all. Other people may read it.
        if (BuildConfig.DEBUG) Timber.plant(Timber.DebugTree())
        Notifications.createChannels(this)
        val theme = model.settings.getInt(Constants.SETTING_THEME, AppCompatDelegate.MODE_NIGHT_FOLLOW_SYSTEM)
        AppCompatDelegate.setDefaultNightMode(theme)
    }
}
