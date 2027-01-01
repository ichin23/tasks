package com.pedro.routine.android.notifications

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import com.pedro.routine.android.AndroidConfigStorage
import com.pedro.routine.android.widget.LinityTasksWidget
import com.pedro.routine.android.widget.SharedPrefsWidgetCacheStore
import com.pedro.routine.model.AppSettings
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.WorkoutDashboardResponse
import com.pedro.routine.network.RoutineApiClient
import com.pedro.routine.notifications.LocalNotificationKind
import com.pedro.routine.notifications.LocalNotificationPrefs
import com.pedro.routine.notifications.PlannedNotification
import kotlinx.coroutines.withTimeout
import java.util.concurrent.TimeUnit

private class AndroidAlarmBackend(private val context: Context) : AlarmBackend {
    private val appContext = context.applicationContext
    private val alarmManager = appContext.getSystemService(Context.ALARM_SERVICE) as? AlarmManager

    override fun canScheduleExact(): Boolean {
        val am = alarmManager ?: return false
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            am.canScheduleExactAlarms()
        } else {
            true
        }
    }

    override fun scheduleExact(requestCode: Int, notificationId: String, fireAtEpochMs: Long) {
        val am = alarmManager ?: return
        val pi = buildAlarmPendingIntent(requestCode, notificationId)
        am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, fireAtEpochMs, pi)
    }

    override fun scheduleInexact(requestCode: Int, notificationId: String, fireAtEpochMs: Long) {
        val am = alarmManager ?: return
        val pi = buildAlarmPendingIntent(requestCode, notificationId)
        am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, fireAtEpochMs, pi)
    }

    override fun cancel(requestCode: Int, notificationId: String) {
        val am = alarmManager ?: return
        val intent = buildAlarmIntent(notificationId)
        val existing = PendingIntent.getBroadcast(
            appContext,
            requestCode,
            intent,
            PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE,
        )
        if (existing != null) {
            am.cancel(existing)
            existing.cancel()
        }
    }

    private fun buildAlarmIntent(notificationId: String): Intent =
        Intent(appContext, NotificationAlarmReceiver::class.java).apply {
            action = NotificationAlarmReceiver.ACTION_FIRE_ALARM
            setPackage(appContext.packageName)
            putExtra(NotificationAlarmReceiver.EXTRA_NOTIFICATION_ID, notificationId)
        }

    private fun buildAlarmPendingIntent(requestCode: Int, notificationId: String): PendingIntent =
        PendingIntent.getBroadcast(
            appContext,
            requestCode,
            buildAlarmIntent(notificationId),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
}

object LocalNotificationScheduler {
    private const val TAG = "LocalNotifScheduler"
    private const val PERIODIC_SYNC_WORK_NAME = "linity_notification_sync"
    private const val IMMEDIATE_SYNC_WORK_NAME = "linity_notification_sync_now"
    private const val SYNC_TIMEOUT_MS = 10_000L

    @Volatile
    private var coordinatorInstance: LocalNotificationCoordinator? = null
    private val lock = Any()

    internal fun coordinator(context: Context): LocalNotificationCoordinator {
        val appContext = context.applicationContext
        return coordinatorInstance ?: synchronized(lock) {
            coordinatorInstance ?: LocalNotificationCoordinator(
                persistence = SharedPrefsNotificationPersistence(appContext),
                alarmBackend = AndroidAlarmBackend(appContext),
                hasNotificationPermission = {
                    LinityNotificationHelper.hasNotificationPermission(appContext)
                },
                onStateChanged = { state -> LocalNotificationStateBus.emit(state) },
            ).also { coordinatorInstance = it }
        }
    }

    fun canScheduleExactAlarms(context: Context): Boolean =
        AndroidAlarmBackend(context.applicationContext).canScheduleExact()

    fun migrateLegacyIfNeeded(context: Context): Boolean {
        val migrated = coordinator(context).migrateLegacyIfNeeded()
        if (migrated) {
            ensurePeriodicSync(context)
        }
        return migrated
    }

    fun rescheduleFromData(
        context: Context,
        overview: ScheduleOverview?,
        hydration: HydrationStatus?,
        workoutDashboard: WorkoutDashboardResponse?,
        modules: FeatureModules,
        syncedNow: Boolean = false,
        forceReapply: Boolean = false,
    ): LocalNotificationRuntimeState {
        val state = coordinator(context).rescheduleFromData(
            overview = overview,
            hydration = hydration,
            workoutDashboard = workoutDashboard,
            modules = modules,
            syncedNow = syncedNow,
            forceReapply = forceReapply,
        )
        ensurePeriodicSync(context, state.prefs.enabled)
        return state
    }

    fun rescheduleFromCache(
        context: Context,
        forceReapply: Boolean = false,
    ): LocalNotificationRuntimeState {
        val state = coordinator(context).rescheduleFromCache(forceReapply = forceReapply)
        ensurePeriodicSync(context, state.prefs.enabled)
        return state
    }

    fun updatePrefs(
        context: Context,
        transform: (LocalNotificationPrefs) -> LocalNotificationPrefs,
    ): LocalNotificationRuntimeState {
        val state = coordinator(context).updatePrefs(transform)
        ensurePeriodicSync(context, state.prefs.enabled)
        return state
    }

    fun cancelAll(context: Context, clearCache: Boolean = false): LocalNotificationRuntimeState {
        val appContext = context.applicationContext
        val state = coordinator(appContext).cancelAll(clearCache = clearCache)
        val isConfigured = AndroidConfigStorage(appContext).load().isConfigured
        if (!state.prefs.enabled || !isConfigured) {
            cancelPeriodicSync(appContext)
        }
        return state
    }

    fun findActiveAlarm(context: Context, notificationId: String): PlannedNotification? =
        coordinator(context).findActiveAlarm(notificationId)

    fun isAlreadyFired(context: Context, notificationId: String): Boolean =
        coordinator(context).isAlreadyFired(notificationId)

    fun markFired(context: Context, notificationId: String, kind: LocalNotificationKind) {
        coordinator(context).markFired(notificationId, kind)
    }

    fun loadCachedSnapshot(context: Context): CachedNotificationData =
        SharedPrefsNotificationPersistence(context.applicationContext).loadCachedSnapshot()

    fun loadRuntimeState(context: Context): LocalNotificationRuntimeState =
        SharedPrefsNotificationPersistence(context.applicationContext).loadState()

    fun ensurePeriodicSync(context: Context, enabledOverride: Boolean? = null) {
        val appContext = context.applicationContext
        val enabled = enabledOverride ?: loadRuntimeState(appContext).prefs.enabled
        val wm = runCatching { WorkManager.getInstance(appContext) }.getOrNull() ?: return
        if (!enabled) {
            wm.cancelUniqueWork(PERIODIC_SYNC_WORK_NAME)
            return
        }
        val constraints = Constraints.Builder()
            .setRequiredNetworkType(NetworkType.CONNECTED)
            .build()
        val request = PeriodicWorkRequestBuilder<NotificationSyncWorker>(30, TimeUnit.MINUTES)
            .setConstraints(constraints)
            .build()
        wm.enqueueUniquePeriodicWork(
            PERIODIC_SYNC_WORK_NAME,
            ExistingPeriodicWorkPolicy.KEEP,
            request,
        )
    }

    fun enqueueImmediateSync(context: Context) {
        val appContext = context.applicationContext
        val wm = runCatching { WorkManager.getInstance(appContext) }.getOrNull() ?: return
        val constraints = Constraints.Builder()
            .setRequiredNetworkType(NetworkType.CONNECTED)
            .build()
        val req = OneTimeWorkRequestBuilder<NotificationSyncWorker>()
            .setConstraints(constraints)
            .build()
        wm.enqueueUniqueWork(IMMEDIATE_SYNC_WORK_NAME, ExistingWorkPolicy.REPLACE, req)
    }

    private fun cancelPeriodicSync(context: Context) {
        runCatching { WorkManager.getInstance(context.applicationContext) }
            .getOrNull()
            ?.cancelUniqueWork(PERIODIC_SYNC_WORK_NAME)
    }

    suspend fun syncNow(context: Context): Boolean {
        val appContext = context.applicationContext
        val runtime = loadRuntimeState(appContext)
        if (!runtime.prefs.enabled) {
            cancelAll(appContext, clearCache = false)
            return true
        }
        val cfg = AndroidConfigStorage(appContext).load()
        if (!cfg.isConfigured) {
            coordinator(appContext).recordSyncError("Configure URL e token do servidor antes de sincronizar.")
            return false
        }

        val previousSnapshot = loadCachedSnapshot(appContext)
        val api = RoutineApiClient(cfg.serverUrl, cfg.authToken)
        return try {
            val overview = withTimeout(SYNC_TIMEOUT_MS) { api.overview() }
            val settings = runCatching { withTimeout(SYNC_TIMEOUT_MS) { api.appSettings() } }.getOrNull()
            val effectiveModules = settings?.modules
                ?: previousSnapshot.takeIf { it.overview != null || it.hydration != null }?.modules
                ?: cfg.modules
            val hydration = if (effectiveModules.hydration) {
                runCatching { withTimeout(SYNC_TIMEOUT_MS) { api.hydrationStatus() } }.getOrNull()
            } else {
                null
            }
            val workouts = if (effectiveModules.workouts) {
                runCatching { withTimeout(SYNC_TIMEOUT_MS) { api.workoutDashboard() } }.getOrNull()
            } else {
                null
            }

            val merged = mergeSyncedSnapshot(
                previous = previousSnapshot,
                freshOverview = overview,
                freshSettings = settings,
                freshHydration = hydration,
                freshWorkouts = workouts,
                fallbackModules = cfg.modules,
            )

            rescheduleFromData(
                context = appContext,
                overview = merged.overview,
                hydration = merged.hydration,
                workoutDashboard = merged.workoutDashboard,
                modules = merged.modules,
                syncedNow = true,
            )

            // Opportunistically refresh home-screen widget cache
            runCatching {
                SharedPrefsWidgetCacheStore(appContext).saveFromApp(
                    overview = overview,
                    serverUrl = cfg.serverUrl,
                )
                LinityTasksWidget.triggerRender(appContext)
            }
            true
        } catch (t: Throwable) {
            Log.w(TAG, "Background notification sync failed: ${t.message}")
            coordinator(appContext).recordSyncError("Offline no último sync (mantendo lembretes locais).")
            false
        } finally {
            api.close()
        }
    }
}

internal fun mergeSyncedSnapshot(
    previous: CachedNotificationData,
    freshOverview: ScheduleOverview,
    freshSettings: AppSettings?,
    freshHydration: HydrationStatus?,
    freshWorkouts: WorkoutDashboardResponse?,
    fallbackModules: FeatureModules,
): CachedNotificationData {
    val hasPriorSnapshot = previous.overview != null || previous.hydration != null || previous.workoutDashboard != null
    val modules = freshSettings?.modules ?: if (hasPriorSnapshot) previous.modules else fallbackModules
    val hydration = if (modules.hydration) {
        freshHydration ?: previous.hydration
    } else {
        null
    }
    val workouts = if (modules.workouts) {
        freshWorkouts ?: previous.workoutDashboard
    } else {
        null
    }
    return CachedNotificationData(
        overview = freshOverview,
        hydration = hydration,
        workoutDashboard = workouts,
        modules = modules,
    )
}
