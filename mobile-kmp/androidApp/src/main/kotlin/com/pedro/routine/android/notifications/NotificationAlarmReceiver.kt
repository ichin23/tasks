package com.pedro.routine.android.notifications

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import com.pedro.routine.android.AndroidConfigStorage
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.WorkoutDashboardResponse
import com.pedro.routine.network.RoutineApiClient
import com.pedro.routine.notifications.LocalNotificationKind
import com.pedro.routine.notifications.PlannedNotification
import com.pedro.routine.notifications.PreFireDecision
import com.pedro.routine.notifications.evaluateBlockPreFire
import com.pedro.routine.notifications.evaluateHydrationPreFire
import com.pedro.routine.notifications.refreshMorningBriefingCopy
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.datetime.TimeZone

class NotificationAlarmReceiver : BroadcastReceiver() {

    override fun onReceive(context: Context, intent: Intent?) {
        if (intent?.action != ACTION_FIRE_ALARM) return
        val notificationId = intent.getStringExtra(EXTRA_NOTIFICATION_ID)?.takeIf { it.isNotBlank() } ?: return

        val appContext = context.applicationContext
        val pendingResult = goAsync()
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            try {
                withTimeoutOrNull(OVERALL_RECEIVER_TIMEOUT_MS) {
                    handleAlarm(appContext, notificationId)
                }
            } catch (t: Throwable) {
                Log.e(TAG, "Error handling local notification alarm $notificationId", t)
            } finally {
                pendingResult.finish()
            }
        }
    }

    private suspend fun handleAlarm(context: Context, notificationId: String) {
        val runtime = LocalNotificationScheduler.loadRuntimeState(context)
        if (!runtime.prefs.enabled) return
        if (!LinityNotificationHelper.hasNotificationPermission(context)) return
        if (LocalNotificationScheduler.isAlreadyFired(context, notificationId)) return

        val planned = LocalNotificationScheduler.findActiveAlarm(context, notificationId) ?: return
        if (!isCategoryEnabled(runtime.prefs, planned.kind)) return

        val cachedBeforeFire = LocalNotificationScheduler.loadCachedSnapshot(context)
        val outcome = runBestEffortPreFireCheck(context, planned, cachedBeforeFire)
        val finalNotification = outcome.notificationToShow ?: return

        LocalNotificationScheduler.markFired(context, planned.id, planned.kind)
        LinityNotificationHelper.showPlannedNotification(context, finalNotification)

        val mergedSnapshot = mergePreFireSnapshot(cachedBeforeFire, outcome)
        val hasFreshData = outcome.freshOverview != null ||
            outcome.freshHydration != null ||
            outcome.freshWorkouts != null
        if (planned.kind == LocalNotificationKind.HYDRATION || hasFreshData) {
            LocalNotificationScheduler.rescheduleFromData(
                context = context,
                overview = mergedSnapshot.overview,
                hydration = mergedSnapshot.hydration,
                workoutDashboard = mergedSnapshot.workoutDashboard,
                modules = mergedSnapshot.modules,
                syncedNow = hasFreshData,
            )
        }
    }

    private fun isCategoryEnabled(
        prefs: com.pedro.routine.notifications.LocalNotificationPrefs,
        kind: LocalNotificationKind,
    ): Boolean = when (kind) {
        LocalNotificationKind.BLOCK_REMINDER -> prefs.blockRemindersEnabled
        LocalNotificationKind.MORNING_BRIEFING -> prefs.morningBriefingEnabled
        LocalNotificationKind.EVENING_CHECKIN -> prefs.eveningCheckinEnabled
        LocalNotificationKind.HYDRATION -> true
        LocalNotificationKind.TEST -> true
    }

    /**
     * Best-effort server check (3s timeout) to suppress stale alerts if the user already completed
     * the block or logged water on Desktop/MCP. Falls back to [planned] when offline or timed out.
     */
    private suspend fun runBestEffortPreFireCheck(
        context: Context,
        planned: PlannedNotification,
        cached: CachedNotificationData,
    ): PreFireOutcome {
        if (planned.kind == LocalNotificationKind.EVENING_CHECKIN || planned.kind == LocalNotificationKind.TEST) {
            return PreFireOutcome(notificationToShow = planned)
        }

        val cfg = AndroidConfigStorage(context).load()
        if (!cfg.isConfigured) return PreFireOutcome(notificationToShow = planned)

        val nowMs = System.currentTimeMillis()
        val tz = TimeZone.currentSystemDefault()
        val api = RoutineApiClient(cfg.serverUrl, cfg.authToken)
        return try {
            withTimeout(PRE_FIRE_NETWORK_TIMEOUT_MS) {
                when (planned.kind) {
                    LocalNotificationKind.BLOCK_REMINDER -> {
                        val freshOverview = api.overview()
                        val freshWorkouts = if (planned.blockKind == BlockKind.HABIT && cached.modules.workouts) {
                            runCatching { api.workoutDashboard() }.getOrNull() ?: cached.workoutDashboard
                        } else {
                            cached.workoutDashboard
                        }
                        when (
                            val decision = evaluateBlockPreFire(
                                planned = planned,
                                nowEpochMs = nowMs,
                                timeZone = tz,
                                freshOverview = freshOverview,
                                freshWorkouts = freshWorkouts,
                                modules = cached.modules,
                            )
                        ) {
                            is PreFireDecision.Fire -> PreFireOutcome(
                                notificationToShow = decision.notification,
                                freshOverview = freshOverview,
                                freshWorkouts = freshWorkouts,
                            )
                            is PreFireDecision.SkipAndReschedule -> {
                                Log.d(TAG, "Suppressing stale block alert ${planned.id}: ${decision.reason}")
                                LocalNotificationScheduler.rescheduleFromData(
                                    context = context,
                                    overview = freshOverview,
                                    hydration = cached.hydration,
                                    workoutDashboard = freshWorkouts,
                                    modules = cached.modules,
                                    syncedNow = true,
                                )
                                PreFireOutcome(notificationToShow = null)
                            }
                        }
                    }

                    LocalNotificationKind.HYDRATION -> {
                        val freshHydration = api.hydrationStatus()
                        when (
                            val decision = evaluateHydrationPreFire(
                                planned = planned,
                                nowEpochMs = nowMs,
                                freshHydration = freshHydration,
                                freshOverview = cached.overview,
                                modules = cached.modules,
                            )
                        ) {
                            is PreFireDecision.Fire -> PreFireOutcome(
                                notificationToShow = decision.notification,
                                freshHydration = freshHydration,
                            )
                            is PreFireDecision.SkipAndReschedule -> {
                                Log.d(TAG, "Suppressing stale hydration alert ${planned.id}: ${decision.reason}")
                                LocalNotificationScheduler.rescheduleFromData(
                                    context = context,
                                    overview = cached.overview,
                                    hydration = freshHydration,
                                    workoutDashboard = cached.workoutDashboard,
                                    modules = cached.modules,
                                    syncedNow = true,
                                )
                                PreFireOutcome(notificationToShow = null)
                            }
                        }
                    }

                    LocalNotificationKind.MORNING_BRIEFING -> {
                        val freshOverview = api.overview()
                        val freshWorkouts = if (cached.modules.workouts) {
                            runCatching { api.workoutDashboard() }.getOrNull() ?: cached.workoutDashboard
                        } else {
                            cached.workoutDashboard
                        }
                        PreFireOutcome(
                            notificationToShow = refreshMorningBriefingCopy(
                                planned = planned,
                                timeZone = tz,
                                freshOverview = freshOverview,
                                freshWorkouts = freshWorkouts,
                                modules = cached.modules,
                            ),
                            freshOverview = freshOverview,
                            freshWorkouts = freshWorkouts,
                        )
                    }

                    LocalNotificationKind.EVENING_CHECKIN, LocalNotificationKind.TEST ->
                        PreFireOutcome(notificationToShow = planned)
                }
            }
        } catch (t: Throwable) {
            Log.d(TAG, "Pre-fire check fell back to offline cached alert: ${t.message}")
            PreFireOutcome(notificationToShow = planned)
        } finally {
            api.close()
        }
    }

    companion object {
        private const val TAG = "NotifAlarmReceiver"
        private const val PRE_FIRE_NETWORK_TIMEOUT_MS = 3_000L
        private const val OVERALL_RECEIVER_TIMEOUT_MS = 4_500L
        const val ACTION_FIRE_ALARM = "com.pedro.routine.android.notifications.ACTION_FIRE_ALARM"
        const val EXTRA_NOTIFICATION_ID = "extra_notification_id"
    }
}

internal data class PreFireOutcome(
    val notificationToShow: PlannedNotification?,
    val freshOverview: ScheduleOverview? = null,
    val freshHydration: HydrationStatus? = null,
    val freshWorkouts: WorkoutDashboardResponse? = null,
)

internal fun mergePreFireSnapshot(
    cached: CachedNotificationData,
    outcome: PreFireOutcome,
): CachedNotificationData = cached.copy(
    overview = outcome.freshOverview ?: cached.overview,
    hydration = outcome.freshHydration ?: cached.hydration,
    workoutDashboard = outcome.freshWorkouts ?: cached.workoutDashboard,
)
