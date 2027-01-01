package com.pedro.routine.android.notifications

import android.app.AlarmManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

class NotificationBootReceiver : BroadcastReceiver() {

    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action
        if (!isAllowedBootAction(action)) return

        val appContext = context.applicationContext
        LinityNotificationHelper.ensureChannels(appContext)
        LocalNotificationScheduler.migrateLegacyIfNeeded(appContext)

        val state = LocalNotificationScheduler.rescheduleFromCache(appContext, forceReapply = true)
        if (state.prefs.enabled) {
            LocalNotificationScheduler.ensurePeriodicSync(appContext, enabledOverride = true)
            if (action == Intent.ACTION_MY_PACKAGE_REPLACED || action == Intent.ACTION_BOOT_COMPLETED) {
                LocalNotificationScheduler.enqueueImmediateSync(appContext)
            }
        }
    }

    companion object {
        private val ALLOWED_ACTIONS = setOf(
            Intent.ACTION_BOOT_COMPLETED,
            Intent.ACTION_TIME_CHANGED,
            Intent.ACTION_TIMEZONE_CHANGED,
            Intent.ACTION_MY_PACKAGE_REPLACED,
            AlarmManager.ACTION_SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED,
        )

        fun isAllowedBootAction(action: String?): Boolean =
            action != null && action in ALLOWED_ACTIONS
    }
}
