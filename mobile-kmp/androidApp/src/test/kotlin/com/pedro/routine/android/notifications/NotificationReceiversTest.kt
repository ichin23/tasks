package com.pedro.routine.android.notifications

import com.pedro.routine.model.AppSettings
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.HydrationSettings
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.Priority
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.Task
import com.pedro.routine.model.TaskStatus
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

class NotificationReceiversTest {

    private class FakeActionApi(
        var failNetwork: Boolean = false,
        var overviewToReturn: ScheduleOverview = ScheduleOverview(generatedAt = ""),
        var hydrationToReturn: HydrationStatus = HydrationStatus(
            date = "2027-01-02",
            settings = HydrationSettings(enabled = true, dailyGoalMl = 2500, defaultCupMl = 250),
            todayTotalMl = 500,
            remainingMl = 2000,
        ),
        var appSettingsToReturn: AppSettings = AppSettings(autoRescheduleEnabled = true),
    ) : NotificationActionApi {
        val loggedWaterAmounts = mutableListOf<Int>()
        val completedBlocks = mutableListOf<Pair<String, BlockStatus>>()
        val reportedTaskProgress = mutableListOf<Triple<String, Int, Pair<Boolean, Boolean>>>()

        override suspend fun logWater(amountMl: Int): HydrationStatus {
            if (failNetwork) throw IOException("offline")
            loggedWaterAmounts += amountMl
            return hydrationToReturn
        }

        override suspend fun setBlockStatus(blockId: String, status: BlockStatus) {
            if (failNetwork) throw IOException("offline")
            completedBlocks += blockId to status
        }

        override suspend fun reportTaskProgress(
            taskId: String,
            addActualMinutes: Int,
            markDone: Boolean,
            autoReschedule: Boolean,
        ) {
            if (failNetwork) throw IOException("offline")
            reportedTaskProgress += Triple(taskId, addActualMinutes, markDone to autoReschedule)
        }

        override suspend fun fetchOverview(): ScheduleOverview {
            if (failNetwork) throw IOException("offline")
            return overviewToReturn
        }

        override suspend fun fetchAppSettings(): AppSettings {
            if (failNetwork) throw IOException("offline")
            return appSettingsToReturn
        }

        override fun close() {}
    }

    @Test
    fun boot_receiver_allowlists_only_expected_system_actions() {
        assertTrue(NotificationBootReceiver.isAllowedBootAction("android.intent.action.BOOT_COMPLETED"))
        assertTrue(NotificationBootReceiver.isAllowedBootAction("android.intent.action.TIME_SET"))
        assertTrue(NotificationBootReceiver.isAllowedBootAction("android.intent.action.TIMEZONE_CHANGED"))
        assertTrue(NotificationBootReceiver.isAllowedBootAction("android.intent.action.MY_PACKAGE_REPLACED"))
        assertTrue(
            NotificationBootReceiver.isAllowedBootAction(
                "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED",
            ),
        )

        assertFalse(NotificationBootReceiver.isAllowedBootAction(null))
        assertFalse(NotificationBootReceiver.isAllowedBootAction(""))
        assertFalse(NotificationBootReceiver.isAllowedBootAction("com.evil.SPOOFED_BOOT"))
    }

    @Test
    fun action_executor_logs_water_refreshes_hydration_and_reschedules() = runTest {
        val api = FakeActionApi()
        var rescheduledHydration: HydrationStatus? = null
        val executor = NotificationActionExecutor(
            apiFactory = { api },
            loadCachedSnapshot = { CachedNotificationData(modules = FeatureModules()) },
            onHydrationUpdated = { hyd -> rescheduledHydration = hyd },
            onOverviewUpdated = {},
        )

        val outcome = executor.handleLogWater(250)
        assertTrue(outcome is NotificationActionOutcome.Success)
        assertEquals(listOf(250), api.loggedWaterAmounts)
        assertEquals(500, rescheduledHydration?.todayTotalMl)
    }

    @Test
    fun action_executor_completes_task_block_and_reports_task_progress_with_auto_reschedule() = runTest {
        val task = Task(
            id = "task-9",
            projectId = "proj-1",
            title = "Estudar Kotlin",
            estimatedMinutes = 60,
            actualMinutes = 0,
            remainingMinutes = 60,
            status = TaskStatus.TODO,
            priorityOverride = Priority.HIGH,
        )
        val cachedOverview = ScheduleOverview(generatedAt = "", tasks = listOf(task))
        val api = FakeActionApi(
            overviewToReturn = cachedOverview,
            appSettingsToReturn = AppSettings(autoRescheduleEnabled = true),
        )
        var overviewRefreshed = false
        val executor = NotificationActionExecutor(
            apiFactory = { api },
            loadCachedSnapshot = { CachedNotificationData(overview = cachedOverview, modules = FeatureModules()) },
            onHydrationUpdated = {},
            onOverviewUpdated = { overviewRefreshed = true },
        )

        // Task block with duration == remainingMinutes -> marks task done & auto-reschedules
        val taskOutcome = executor.handleCompleteBlock(
            blockId = "blk-1",
            blockKind = BlockKind.TASK,
            taskId = "task-9",
            durationMinutes = 60,
        )
        assertTrue(taskOutcome is NotificationActionOutcome.Success)
        assertEquals(listOf("blk-1" to BlockStatus.COMPLETED), api.completedBlocks)
        assertEquals(listOf(Triple("task-9", 60, true to true)), api.reportedTaskProgress)
        assertTrue(overviewRefreshed)

        // Non-task block only calls setBlockStatus, never reportTaskProgress
        api.completedBlocks.clear()
        api.reportedTaskProgress.clear()
        val workOutcome = executor.handleCompleteBlock(
            blockId = "blk-2",
            blockKind = BlockKind.WORK,
            taskId = null,
            durationMinutes = 45,
        )
        assertTrue(workOutcome is NotificationActionOutcome.Success)
        assertEquals(listOf("blk-2" to BlockStatus.COMPLETED), api.completedBlocks)
        assertTrue(api.reportedTaskProgress.isEmpty())
    }

    @Test
    fun action_executor_returns_error_message_on_network_failure() = runTest {
        val api = FakeActionApi(failNetwork = true)
        val executor = NotificationActionExecutor(
            apiFactory = { api },
            loadCachedSnapshot = { CachedNotificationData() },
            onHydrationUpdated = {},
            onOverviewUpdated = {},
        )

        val waterFail = executor.handleLogWater(250)
        assertTrue(waterFail is NotificationActionOutcome.Failure)
        assertTrue((waterFail as NotificationActionOutcome.Failure).userMessage.contains("250 ml"))

        val blockFail = executor.handleCompleteBlock("blk-1", BlockKind.PERSONAL, null, 30)
        assertTrue(blockFail is NotificationActionOutcome.Failure)
        assertTrue((blockFail as NotificationActionOutcome.Failure).userMessage.contains("concluir"))
    }
}
