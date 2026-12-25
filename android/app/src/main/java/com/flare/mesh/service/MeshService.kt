package com.flare.mesh.service

import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.flare.mesh.FlareApplication
import com.flare.mesh.util.Constants
import timber.log.Timber

/**
 * Keeps the app alive in the background, so that messages still move. The work
 * itself is in [Mesh].
 */
class MeshService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        // Without the permission, Android does not allow this kind of service.
        if (!Mesh.allowed(this)) {
            stopSelf()
            return START_NOT_STICKY
        }
        val type = when {
            Build.VERSION.SDK_INT < Build.VERSION_CODES.Q -> 0
            // Android 10 and 11 count a Bluetooth search as a location, and
            // stop it in the background without this second type.
            Build.VERSION.SDK_INT < Build.VERSION_CODES.S ->
                ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE or ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
            else -> ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
        }
        try {
            ServiceCompat.startForeground(this, Constants.NOTIFICATION_SERVICE, Notifications.service(this), type)
        } catch (e: IllegalStateException) {
            // Android 12 and later: after Android itself ended the app, it may
            // refuse a restart from the background. The next opened screen starts it.
            Timber.w(e, "Android does not allow the service now")
            stopSelf()
            return START_NOT_STICKY
        }
        // Android may start the service again without any screen.
        (application as FlareApplication).model.open()
        return START_STICKY
    }

    companion object {
        /** Call it only from a visible screen, with the Bluetooth permission. */
        fun start(context: Context) =
            ContextCompat.startForegroundService(context, Intent(context, MeshService::class.java))

        fun stop(context: Context) = context.stopService(Intent(context, MeshService::class.java))
    }
}
