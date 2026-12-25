package com.flare.mesh.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.flare.mesh.R
import com.flare.mesh.ui.MainActivity
import com.flare.mesh.util.Constants

/**
 * Notifications. They never show names or text: a locked phone may be in
 * somebody else's hands.
 */
object Notifications {
    fun createChannels(context: Context) {
        manager(context).createNotificationChannels(
            listOf(
                NotificationChannel(
                    Constants.CHANNEL_SERVICE, text(context, R.string.channel_service),
                    NotificationManager.IMPORTANCE_LOW,
                ),
                NotificationChannel(
                    Constants.CHANNEL_MESSAGES, text(context, R.string.channel_messages),
                    NotificationManager.IMPORTANCE_HIGH,
                ),
            ),
        )
    }

    /** Android shows this one as long as Flare works in the background. */
    fun service(context: Context): Notification =
        build(context, Constants.CHANNEL_SERVICE, R.string.notification_service).setOngoing(true).build()

    fun message(context: Context) =
        show(context, Constants.NOTIFICATION_MESSAGE, R.string.notification_message, silent = false)

    /** Without a sound: strangers can send many requests. */
    fun request(context: Context) =
        show(context, Constants.NOTIFICATION_REQUEST, R.string.notification_request, silent = true)

    /** Removes the message notifications, but not the one of the service. */
    fun clear(context: Context) {
        manager(context).cancel(Constants.NOTIFICATION_MESSAGE)
        manager(context).cancel(Constants.NOTIFICATION_REQUEST)
    }

    // Without the permission, Android drops the notification. That is fine.
    private fun show(context: Context, id: Int, text: Int, silent: Boolean) = manager(context).notify(
        id, build(context, Constants.CHANNEL_MESSAGES, text).setAutoCancel(true).setSilent(silent).build(),
    )

    private fun build(context: Context, channel: String, text: Int): NotificationCompat.Builder {
        val open = PendingIntent.getActivity(
            context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(context, channel)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(text(context, R.string.app_name))
            .setContentText(text(context, text))
            .setContentIntent(open)
    }

    /** The language of the app can be another one than that of the phone. */
    private fun text(context: Context, id: Int) = ContextCompat.getContextForLanguage(context).getString(id)

    private fun manager(context: Context) = context.getSystemService(NotificationManager::class.java)
}
