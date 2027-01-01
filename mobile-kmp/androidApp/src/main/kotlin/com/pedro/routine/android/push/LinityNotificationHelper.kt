package com.pedro.routine.android.push

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.pedro.routine.android.MainActivity
import com.pedro.routine.android.R
import com.pedro.routine.model.PushNotificationPayload

object LinityNotificationHelper {
    const val CHANNEL_REMINDERS = "linity_reminders"
    const val CHANNEL_BRIEFINGS = "linity_briefings"
    const val CHANNEL_HYDRATION = "linity_hydration"
    private const val TAG = "LinityNotifHelper"

    fun ensureChannels(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            ?: return

        val reminders = NotificationChannel(
            CHANNEL_REMINDERS,
            "Lembretes de blocos",
            NotificationManager.IMPORTANCE_HIGH,
        ).apply {
            description = "Alertas antes de aulas, tarefas, hábitos e treinos."
        }

        val briefings = NotificationChannel(
            CHANNEL_BRIEFINGS,
            "Resumos e check-ins",
            NotificationManager.IMPORTANCE_DEFAULT,
        ).apply {
            description = "Briefing matinal, check-in noturno e avisos do agente."
        }

        val hydration = NotificationChannel(
            CHANNEL_HYDRATION,
            "Hidratação",
            NotificationManager.IMPORTANCE_DEFAULT,
        ).apply {
            description = "Lembretes periódicos para beber água ao longo do dia."
        }

        nm.createNotificationChannel(reminders)
        nm.createNotificationChannel(briefings)
        nm.createNotificationChannel(hydration)
    }

    fun hasNotificationPermission(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return true
        return ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.POST_NOTIFICATIONS,
        ) == PackageManager.PERMISSION_GRANTED
    }

    fun showNotification(context: Context, payload: PushNotificationPayload) {
        if (!hasNotificationPermission(context)) {
            Log.w(TAG, "POST_NOTIFICATIONS not granted; dropping push notification")
            return
        }

        ensureChannels(context)

        val isHydration = payload.kind == "hydration"
        val isHigh = !isHydration && (payload.priority >= 4 || payload.kind == "reminder" || payload.kind == "test")
        val channelId = when {
            isHydration -> CHANNEL_HYDRATION
            isHigh -> CHANNEL_REMINDERS
            else -> CHANNEL_BRIEFINGS
        }

        val launchIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
            if (isHydration) {
                putExtra(MainActivity.EXTRA_OPEN_HYDRATION, true)
            }
        }
        val requestCode = if (isHydration) 1002 else 0
        val pendingIntent = PendingIntent.getActivity(
            context,
            requestCode,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val notification = NotificationCompat.Builder(context, channelId)
            .setSmallIcon(R.drawable.ic_linity_mark)
            .setContentTitle(payload.title.ifBlank { "Linity" })
            .setContentText(payload.body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(payload.body))
            .setPriority(
                if (isHigh) NotificationCompat.PRIORITY_HIGH else NotificationCompat.PRIORITY_DEFAULT,
            )
            .setAutoCancel(true)
            .setContentIntent(pendingIntent)
            .build()

        val notificationId = payload.blockId?.hashCode()
            ?: (System.currentTimeMillis() and 0x7FFFFFFF).toInt()

        try {
            NotificationManagerCompat.from(context).notify(notificationId, notification)
        } catch (se: SecurityException) {
            Log.w(TAG, "SecurityException posting notification", se)
        }
    }
}
