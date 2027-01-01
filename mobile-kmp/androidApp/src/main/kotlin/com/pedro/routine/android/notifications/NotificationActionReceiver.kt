package com.pedro.routine.android.notifications

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.core.app.NotificationManagerCompat
import com.pedro.routine.android.AndroidConfigStorage
import com.pedro.routine.android.widget.LinityTasksWidget
import com.pedro.routine.android.widget.SharedPrefsWidgetCacheStore
import com.pedro.routine.model.AppSettings
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.LogWaterRequest
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.shouldCompleteWholeTask
import com.pedro.routine.network.RoutineApiClient
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout

interface NotificationActionApi {
    suspend fun logWater(amountMl: Int): HydrationStatus
    suspend fun setBlockStatus(blockId: String, status: BlockStatus)
    suspend fun reportTaskProgress(
        taskId: String,
        addActualMinutes: Int,
        markDone: Boolean,
        autoReschedule: Boolean,
    )
    suspend fun fetchOverview(): ScheduleOverview
    suspend fun fetchAppSettings(): AppSettings
    fun close()
}

private class RoutineNotificationActionApi(
    private val client: RoutineApiClient,
) : NotificationActionApi {
    override suspend fun logWater(amountMl: Int): HydrationStatus =
        client.logWater(LogWaterRequest(amountMl = amountMl))

    override suspend fun setBlockStatus(blockId: String, status: BlockStatus) {
        client.setBlockStatus(blockId, status)
    }

    override suspend fun reportTaskProgress(
        taskId: String,
        addActualMinutes: Int,
        markDone: Boolean,
        autoReschedule: Boolean,
    ) {
        client.reportTaskProgress(
            taskId = taskId,
            addActualMinutes = addActualMinutes,
            markDone = markDone,
            autoReschedule = autoReschedule,
        )
    }

    override suspend fun fetchOverview(): ScheduleOverview = client.overview()

    override suspend fun fetchAppSettings(): AppSettings = client.appSettings()

    override fun close() {
        client.close()
    }
}

sealed interface NotificationActionOutcome {
    data object Success : NotificationActionOutcome
    data class Failure(val userMessage: String) : NotificationActionOutcome
}

class NotificationActionExecutor(
    private val apiFactory: () -> NotificationActionApi?,
    private val loadCachedSnapshot: () -> CachedNotificationData,
    private val onHydrationUpdated: suspend (HydrationStatus) -> Unit,
    private val onOverviewUpdated: suspend (ScheduleOverview) -> Unit,
) {
    suspend fun handleLogWater(amountMl: Int): NotificationActionOutcome {
        val safeMl = amountMl.coerceIn(50, 2000)
        val api = apiFactory() ?: return NotificationActionOutcome.Failure(
            "Configure o servidor no app para registrar +$safeMl ml.",
        )
        return try {
            val freshHydration = api.logWater(safeMl)
            onHydrationUpdated(freshHydration)
            NotificationActionOutcome.Success
        } catch (t: Throwable) {
            NotificationActionOutcome.Failure(
                "Não foi possível registrar +$safeMl ml (offline). Abra o app para tentar novamente.",
            )
        } finally {
            api.close()
        }
    }

    suspend fun handleCompleteBlock(
        blockId: String,
        blockKind: BlockKind?,
        taskId: String?,
        durationMinutes: Int,
    ): NotificationActionOutcome {
        if (blockId.isBlank()) {
            return NotificationActionOutcome.Failure("Bloco inválido para concluir.")
        }
        val api = apiFactory() ?: return NotificationActionOutcome.Failure(
            "Configure o servidor no app para concluir blocos.",
        )
        return try {
            api.setBlockStatus(blockId, BlockStatus.COMPLETED)
            if (blockKind == BlockKind.TASK && !taskId.isNullOrBlank()) {
                val snapshot = loadCachedSnapshot()
                val linkedTask = snapshot.overview?.tasks?.firstOrNull { it.id == taskId }
                val logged = durationMinutes.coerceAtLeast(1)
                val markDone = shouldCompleteWholeTask(linkedTask, logged, null)
                val autoReschedule = runCatching { api.fetchAppSettings().autoRescheduleEnabled }
                    .getOrDefault(true)
                api.reportTaskProgress(
                    taskId = taskId,
                    addActualMinutes = logged,
                    markDone = markDone,
                    autoReschedule = autoReschedule,
                )
            }
            val freshOverview = runCatching { api.fetchOverview() }.getOrNull()
            if (freshOverview != null) {
                onOverviewUpdated(freshOverview)
            }
            NotificationActionOutcome.Success
        } catch (t: Throwable) {
            NotificationActionOutcome.Failure(
                "Não foi possível concluir o bloco offline. Abra o app para tentar novamente.",
            )
        } finally {
            api.close()
        }
    }
}

class NotificationActionReceiver : BroadcastReceiver() {

    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        if (action != ACTION_LOG_WATER && action != ACTION_COMPLETE_BLOCK) return

        val appContext = context.applicationContext
        val androidNotifId = intent.getIntExtra(EXTRA_ANDROID_NOTIF_ID, -1)
        if (androidNotifId >= 0) {
            NotificationManagerCompat.from(appContext).cancel(androidNotifId)
        }

        val pendingResult = goAsync()
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            try {
                val cfg = AndroidConfigStorage(appContext).load()
                val executor = NotificationActionExecutor(
                    apiFactory = {
                        if (!cfg.isConfigured) {
                            null
                        } else {
                            RoutineNotificationActionApi(
                                RoutineApiClient(cfg.serverUrl, cfg.authToken),
                            )
                        }
                    },
                    loadCachedSnapshot = { LocalNotificationScheduler.loadCachedSnapshot(appContext) },
                    onHydrationUpdated = { freshHydration ->
                        val cached = LocalNotificationScheduler.loadCachedSnapshot(appContext)
                        LocalNotificationScheduler.rescheduleFromData(
                            context = appContext,
                            overview = cached.overview,
                            hydration = freshHydration,
                            workoutDashboard = cached.workoutDashboard,
                            modules = cached.modules,
                            syncedNow = true,
                        )
                    },
                    onOverviewUpdated = { freshOverview ->
                        val cached = LocalNotificationScheduler.loadCachedSnapshot(appContext)
                        LocalNotificationScheduler.rescheduleFromData(
                            context = appContext,
                            overview = freshOverview,
                            hydration = cached.hydration,
                            workoutDashboard = cached.workoutDashboard,
                            modules = cached.modules,
                            syncedNow = true,
                        )
                        runCatching {
                            SharedPrefsWidgetCacheStore(appContext).saveFromApp(
                                overview = freshOverview,
                                serverUrl = cfg.serverUrl,
                            )
                            LinityTasksWidget.triggerRender(appContext)
                        }
                    },
                )

                val outcome = withTimeout(ACTION_TIMEOUT_MS) {
                    when (action) {
                        ACTION_LOG_WATER -> {
                            val amountMl = intent.getIntExtra(EXTRA_AMOUNT_ML, 250)
                            executor.handleLogWater(amountMl)
                        }

                        ACTION_COMPLETE_BLOCK -> {
                            val blockId = intent.getStringExtra(EXTRA_BLOCK_ID).orEmpty()
                            val kindName = intent.getStringExtra(EXTRA_BLOCK_KIND)
                            val blockKind = kindName?.let { name ->
                                runCatching { BlockKind.valueOf(name) }.getOrNull()
                            }
                            val taskId = intent.getStringExtra(EXTRA_TASK_ID)
                            val durationMin = intent.getIntExtra(EXTRA_BLOCK_DURATION_MIN, 30)
                            executor.handleCompleteBlock(blockId, blockKind, taskId, durationMin)
                        }

                        else -> NotificationActionOutcome.Success
                    }
                }

                if (outcome is NotificationActionOutcome.Failure) {
                    LinityNotificationHelper.showActionErrorNotification(appContext, outcome.userMessage)
                }
            } catch (t: Throwable) {
                Log.w(TAG, "Notification quick action failed: ${t.message}")
                LinityNotificationHelper.showActionErrorNotification(
                    appContext,
                    "Não foi possível concluir a ação agora. Abra o Linity para tentar novamente.",
                )
            } finally {
                pendingResult.finish()
            }
        }
    }

    companion object {
        private const val TAG = "NotifActionReceiver"
        private const val ACTION_TIMEOUT_MS = 8_000L
        const val ACTION_LOG_WATER = "com.pedro.routine.android.notifications.ACTION_LOG_WATER"
        const val ACTION_COMPLETE_BLOCK = "com.pedro.routine.android.notifications.ACTION_COMPLETE_BLOCK"

        const val EXTRA_ANDROID_NOTIF_ID = "extra_android_notif_id"
        const val EXTRA_AMOUNT_ML = "extra_amount_ml"
        const val EXTRA_BLOCK_ID = "extra_block_id"
        const val EXTRA_BLOCK_KIND = "extra_block_kind"
        const val EXTRA_TASK_ID = "extra_task_id"
        const val EXTRA_BLOCK_DURATION_MIN = "extra_block_duration_min"
    }
}
