package com.pedro.routine.android.notifications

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
import com.pedro.routine.notifications.LocalNotificationKind
import com.pedro.routine.notifications.PlannedNotification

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
            description = "Briefing matinal, check-in noturno e avisos locais."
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

    fun showPlannedNotification(context: Context, planned: PlannedNotification): Boolean {
        if (!hasNotificationPermission(context)) {
            Log.w(TAG, "POST_NOTIFICATIONS not granted; skipping notification ${planned.id}")
            return false
        }

        ensureChannels(context)

        val isHydration = planned.kind == LocalNotificationKind.HYDRATION
        val isHigh = !isHydration && (
            planned.priority >= 4 ||
                planned.kind == LocalNotificationKind.BLOCK_REMINDER ||
                planned.kind == LocalNotificationKind.TEST
            )
        val channelId = when {
            isHydration -> CHANNEL_HYDRATION
            isHigh -> CHANNEL_REMINDERS
            else -> CHANNEL_BRIEFINGS
        }

        val notificationId = (planned.requestCode.takeIf { it > 0 } ?: planned.id.hashCode()) and 0x7FFFFFFF

        val launchIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
            if (isHydration) {
                putExtra(MainActivity.EXTRA_OPEN_HYDRATION, true)
            }
        }
        val tapRequestCode = if (isHydration) 1002 else notificationId
        val contentIntent = PendingIntent.getActivity(
            context,
            tapRequestCode,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val builder = NotificationCompat.Builder(context, channelId)
            .setSmallIcon(R.drawable.ic_linity_mark)
            .setContentTitle(planned.title.ifBlank { "Linity" })
            .setContentText(planned.body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(planned.body))
            .setPriority(
                if (isHigh) NotificationCompat.PRIORITY_HIGH else NotificationCompat.PRIORITY_DEFAULT,
            )
            .setAutoCancel(true)
            .setContentIntent(contentIntent)

        // Attach quick action buttons using explicit immutable PendingIntents
        if (isHydration && (planned.hydrationCupMl ?: 0) > 0) {
            val cupMl = planned.hydrationCupMl ?: 250
            val actionIntent = Intent(context, NotificationActionReceiver::class.java).apply {
                action = NotificationActionReceiver.ACTION_LOG_WATER
                setPackage(context.packageName)
                putExtra(NotificationActionReceiver.EXTRA_ANDROID_NOTIF_ID, notificationId)
                putExtra(NotificationActionReceiver.EXTRA_AMOUNT_ML, cupMl)
            }
            val actionPi = PendingIntent.getBroadcast(
                context,
                (notificationId xor 0x1A2B3C) and 0x7FFFFFFF,
                actionIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            builder.addAction(0, "+$cupMl ml", actionPi)
        } else if (planned.kind == LocalNotificationKind.BLOCK_REMINDER && !planned.blockId.isNullOrBlank()) {
            val actionIntent = Intent(context, NotificationActionReceiver::class.java).apply {
                action = NotificationActionReceiver.ACTION_COMPLETE_BLOCK
                setPackage(context.packageName)
                putExtra(NotificationActionReceiver.EXTRA_ANDROID_NOTIF_ID, notificationId)
                putExtra(NotificationActionReceiver.EXTRA_BLOCK_ID, planned.blockId)
                putExtra(NotificationActionReceiver.EXTRA_BLOCK_KIND, planned.blockKind?.name)
                putExtra(NotificationActionReceiver.EXTRA_TASK_ID, planned.taskId)
                putExtra(
                    NotificationActionReceiver.EXTRA_BLOCK_DURATION_MIN,
                    planned.blockDurationMinutes ?: 30,
                )
            }
            val actionPi = PendingIntent.getBroadcast(
                context,
                (notificationId xor 0x4D5E6F) and 0x7FFFFFFF,
                actionIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            builder.addAction(0, "Concluir", actionPi)
        }

        return try {
            NotificationManagerCompat.from(context).notify(notificationId, builder.build())
            true
        } catch (se: SecurityException) {
            Log.w(TAG, "SecurityException posting notification", se)
            false
        }
    }

    fun showTestNotification(context: Context): Boolean {
        val sample = PlannedNotification(
            id = "test:${System.currentTimeMillis()}",
            requestCode = ((System.currentTimeMillis() and 0x3FFFFFFF).toInt()).coerceAtLeast(1),
            kind = LocalNotificationKind.TEST,
            fireAtEpochMs = System.currentTimeMillis(),
            title = "Linity — Notificações locais ativas",
            body = "Seus lembretes funcionam direto neste aparelho, sem app externo e até offline.",
            priority = 4,
        )
        return showPlannedNotification(context, sample)
    }

    fun showActionErrorNotification(context: Context, message: String) {
        if (!hasNotificationPermission(context)) return
        ensureChannels(context)
        val launchIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
        }
        val pi = PendingIntent.getActivity(
            context,
            9091,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = NotificationCompat.Builder(context, CHANNEL_BRIEFINGS)
            .setSmallIcon(R.drawable.ic_linity_mark)
            .setContentTitle("Linity")
            .setContentText(message)
            .setStyle(NotificationCompat.BigTextStyle().bigText(message))
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setAutoCancel(true)
            .setContentIntent(pi)
            .build()
        try {
            NotificationManagerCompat.from(context).notify(9091, notification)
        } catch (se: SecurityException) {
            Log.w(TAG, "SecurityException posting action error notification", se)
        }
    }
}
