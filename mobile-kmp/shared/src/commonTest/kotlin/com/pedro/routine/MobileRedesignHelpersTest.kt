package com.pedro.routine

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.ProjectStatus
import com.pedro.routine.model.RecurringHabit
import com.pedro.routine.model.Task
import com.pedro.routine.model.TaskStatus
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.computeFocusSnapshot
import com.pedro.routine.model.computeGridHourBounds
import com.pedro.routine.model.computeHabitWeekProgress
import com.pedro.routine.model.computeProjectProgress
import com.pedro.routine.model.computeTodaySummary
import com.pedro.routine.model.formatClockSeconds
import com.pedro.routine.model.formatProjectRemainingLabel
import com.pedro.routine.model.greetingForHourPt
import com.pedro.routine.model.initialFocusDurationSeconds
import com.pedro.routine.model.layoutOverlappingBlocks
import com.pedro.routine.model.monthYearHeaderPt
import com.pedro.routine.model.shouldCompleteWholeTask
import com.pedro.routine.model.sundayWeekDates
import com.pedro.routine.state.InFlightGuard
import kotlinx.datetime.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.TimeZone
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class MobileRedesignHelpersTest {

    private fun sampleProject(id: String = "p1", name: String = "TCC") = Project(
        id = id,
        name = name,
        priority = Priority.CRITICAL,
        status = ProjectStatus.ACTIVE,
    )

    private fun sampleTask(
        id: String,
        projectId: String = "p1",
        estimatedMinutes: Int,
        remainingMinutes: Int = estimatedMinutes,
        status: TaskStatus = TaskStatus.TODO,
    ) = Task(
        id = id,
        projectId = projectId,
        title = "Task $id",
        estimatedMinutes = estimatedMinutes,
        remainingMinutes = remainingMinutes,
        status = status,
    )

    private fun sampleBlock(
        id: String,
        kind: BlockKind = BlockKind.TASK,
        refId: String? = null,
        startAt: String,
        endAt: String,
        status: BlockStatus = BlockStatus.PLANNED,
        isSkipped: Boolean = false,
    ) = TimeBlock(
        id = id,
        kind = kind,
        refId = refId,
        title = "Block $id",
        startAt = startAt,
        endAt = endAt,
        status = status,
        isSkipped = isSkipped,
    )

    @Test
    fun projectProgressHandlesActiveMultiTaskAndEmptyOrCancelledProjects() {
        val project = sampleProject()
        val tasks = listOf(
            sampleTask("t1", estimatedMinutes = 120, remainingMinutes = 0, status = TaskStatus.DONE),
            sampleTask("t2", estimatedMinutes = 180, remainingMinutes = 60, status = TaskStatus.IN_PROGRESS),
            sampleTask("t3", estimatedMinutes = 60, remainingMinutes = 60, status = TaskStatus.CANCELLED),
        )
        val summary = computeProjectProgress(project, tasks)
        assertEquals(2, summary.totalTasks)
        assertEquals(1, summary.completedTasks)
        assertEquals(1, summary.remainingTasks)
        assertEquals(300, summary.estimatedMinutes)
        assertEquals(240, summary.completedMinutes)
        assertEquals(60, summary.remainingMinutes)
        assertEquals(0.8f, summary.progressFraction, 0.001f)

        val emptySummary = computeProjectProgress(project, emptyList())
        assertEquals(0, emptySummary.totalTasks)
        assertEquals(0, emptySummary.remainingTasks)
        assertEquals(0, emptySummary.remainingMinutes)
        assertEquals(0f, emptySummary.progressFraction, 0.001f)

        val cancelledOnly = computeProjectProgress(
            project,
            listOf(sampleTask("tc", estimatedMinutes = 90, status = TaskStatus.CANCELLED)),
        )
        assertEquals(0, cancelledOnly.totalTasks)
        assertEquals(0, cancelledOnly.remainingTasks)
        assertEquals(0, cancelledOnly.remainingMinutes)
        assertEquals(0f, cancelledOnly.progressFraction, 0.001f)
    }

    @Test
    fun todaySummaryExcludesSkippedAndSleepByDefault() {
        val date = LocalDate(2026, 12, 29)
        val blocks = listOf(
            sampleBlock("b1", BlockKind.TASK, startAt = "2026-12-29T09:00:00Z", endAt = "2026-12-29T11:00:00Z", status = BlockStatus.COMPLETED),
            sampleBlock("b2", BlockKind.CLASS, startAt = "2026-12-29T14:00:00Z", endAt = "2026-12-29T16:00:00Z", status = BlockStatus.PLANNED),
            sampleBlock("b3", BlockKind.SLEEP, startAt = "2026-12-29T00:00:00Z", endAt = "2026-12-29T07:00:00Z", status = BlockStatus.COMPLETED),
            sampleBlock("b4", BlockKind.CLASS, startAt = "2026-12-29T19:00:00Z", endAt = "2026-12-29T21:00:00Z", isSkipped = true),
            sampleBlock("b5", BlockKind.TASK, startAt = "2026-12-30T10:00:00Z", endAt = "2026-12-30T12:00:00Z"),
        )
        val summary = computeTodaySummary(blocks, date, includeSleep = false, timeZone = TimeZone.UTC)
        assertEquals(1, summary.completedBlocks)
        assertEquals(2, summary.totalBlocks)
        assertEquals(240, summary.plannedMinutes)
        assertEquals(0.5f, summary.completionFraction, 0.001f)
    }

    @Test
    fun habitWeekProgressUsesSundayFirstWeekAndSeparatesCompletedFromScheduled() {
        val habit = RecurringHabit(
            id = "h1",
            name = "Academia",
            priority = Priority.HIGH,
            durationMinutes = 75,
            targetPerWeek = 4,
            minPerWeek = 3,
        )
        // Monday 2026-12-28 -> Sunday-first week is Sun 2026-12-27 .. Sat 2027-01-02
        val weekDates = sundayWeekDates(LocalDate(2026, 12, 28))
        val blocks = listOf(
            // Sunday inside current week — COMPLETED
            sampleBlock("hb1", BlockKind.HABIT, refId = "h1", startAt = "2026-12-27T10:00:00Z", endAt = "2026-12-27T11:15:00Z", status = BlockStatus.COMPLETED),
            // Tuesday inside current week — COMPLETED
            sampleBlock("hb2", BlockKind.HABIT, refId = "h1", startAt = "2026-12-29T18:00:00Z", endAt = "2026-12-29T19:15:00Z", status = BlockStatus.COMPLETED),
            // Thursday inside current week — PLANNED
            sampleBlock("hb3", BlockKind.HABIT, refId = "h1", startAt = "2026-12-31T18:00:00Z", endAt = "2026-12-31T19:15:00Z", status = BlockStatus.PLANNED),
            // Friday inside current week — SKIPPED (must not count)
            sampleBlock("hb4", BlockKind.HABIT, refId = "h1", startAt = "2027-01-01T18:00:00Z", endAt = "2027-01-01T19:15:00Z", isSkipped = true),
            // Next Sunday (outside current week — must not count)
            sampleBlock("hb5", BlockKind.HABIT, refId = "h1", startAt = "2027-01-03T10:00:00Z", endAt = "2027-01-03T11:15:00Z", status = BlockStatus.PLANNED),
        )
        val progress = computeHabitWeekProgress(habit, blocks, weekDates, timeZone = TimeZone.UTC)
        assertEquals(2, progress.completedCount)
        assertEquals(1, progress.scheduledCount)
        assertEquals(4, progress.targetPerWeek)
    }

    @Test
    fun weekGridLayoutHandlesOverlapsMidnightCrossingAndBounds() {
        val blocks = listOf(
            sampleBlock("b1", startAt = "2026-12-29T09:00:00Z", endAt = "2026-12-29T11:00:00Z"),
            sampleBlock("b2", startAt = "2026-12-29T10:00:00Z", endAt = "2026-12-29T12:00:00Z"),
            sampleBlock("b3", startAt = "2026-12-29T10:30:00Z", endAt = "2026-12-29T11:30:00Z"),
            sampleBlock("b4", startAt = "2026-12-29T14:00:00Z", endAt = "2026-12-29T15:00:00Z"),
            sampleBlock("b5", startAt = "2026-12-29T23:00:00Z", endAt = "2026-12-30T01:00:00Z"),
        )
        val positioned = layoutOverlappingBlocks(blocks, timeZone = TimeZone.UTC)
        assertEquals(5, positioned.size)

        val cluster = positioned.filter { it.block.id in setOf("b1", "b2", "b3") }
        assertTrue(cluster.all { it.columnCount == 3 })
        assertEquals(setOf(0, 1, 2), cluster.map { it.columnIndex }.toSet())

        val solo = positioned.first { it.block.id == "b4" }
        assertEquals(1, solo.columnCount)
        assertEquals(0, solo.columnIndex)

        val midnight = positioned.first { it.block.id == "b5" }
        assertEquals(23 * 60, midnight.startMinuteOfDay)
        assertEquals(1440, midnight.endMinuteOfDay)
        assertTrue(midnight.endMinuteOfDay > midnight.startMinuteOfDay)

        val bounds = computeGridHourBounds(blocks, timeZone = TimeZone.UTC)
        assertEquals(7, bounds.startHour)
        assertEquals(24, bounds.endHour)
    }

    @Test
    fun focusTimerMathHandlesBackgroundJumpClockSkewAndExtension() {
        val block = sampleBlock("f1", startAt = "2026-12-29T14:00:00Z", endAt = "2026-12-29T15:00:00Z")
        val initial = initialFocusDurationSeconds(block, Instant.parse("2026-12-29T14:20:00Z"))
        assertEquals(40L * 60L, initial)

        // Background jump past target (3900s elapsed vs 3600s planned)
        val overtime = computeFocusSnapshot(
            plannedSeconds = 3600L,
            extraSeconds = 0L,
            accumulatedElapsedSeconds = 0L,
            runningSinceEpochMs = 0L,
            nowEpochMs = 3_900_000L,
        )
        assertTrue(overtime.isOvertime)
        assertEquals(300L, overtime.overtimeSeconds)
        assertEquals(1f, overtime.progressFraction, 0.001f)
        assertEquals("+05:00", overtime.primaryClockText)

        // Extending +15m (900s) pulls timer back into remaining time (4500 - 3900 = 600s = 10:00)
        val extended = computeFocusSnapshot(
            plannedSeconds = 3600L,
            extraSeconds = 900L,
            accumulatedElapsedSeconds = 0L,
            runningSinceEpochMs = 0L,
            nowEpochMs = 3_900_000L,
        )
        assertFalse(extended.isOvertime)
        assertEquals(600L, extended.remainingSeconds)
        assertEquals("10:00", extended.primaryClockText)

        // Negative clock skew clamps cleanly
        val skewed = computeFocusSnapshot(
            plannedSeconds = 1800L,
            extraSeconds = 0L,
            accumulatedElapsedSeconds = 120L,
            runningSinceEpochMs = 10_000L,
            nowEpochMs = 5_000L,
        )
        assertEquals(120L, skewed.elapsedSeconds)
    }

    @Test
    fun shouldCompleteWholeTaskPreservesMultiChunkTasksUnlessExplicit() {
        val multiChunk = sampleTask("t1", estimatedMinutes = 360, remainingMinutes = 180, status = TaskStatus.IN_PROGRESS)
        assertFalse(shouldCompleteWholeTask(multiChunk, elapsedMinutes = 60, explicitOverride = null))
        assertTrue(shouldCompleteWholeTask(multiChunk, elapsedMinutes = 60, explicitOverride = true))

        val finalChunk = sampleTask("t2", estimatedMinutes = 120, remainingMinutes = 60, status = TaskStatus.IN_PROGRESS)
        assertTrue(shouldCompleteWholeTask(finalChunk, elapsedMinutes = 60, explicitOverride = null))
        assertFalse(shouldCompleteWholeTask(finalChunk, elapsedMinutes = 60, explicitOverride = false))
    }

    @Test
    fun greetingClockAndMonthHeaderFormatting() {
        assertEquals("Bom dia", greetingForHourPt(8))
        assertEquals("Boa tarde", greetingForHourPt(14))
        assertEquals("Boa noite", greetingForHourPt(21))
        assertEquals("01:12:45", formatClockSeconds(4365L))
        assertEquals("05:05", formatClockSeconds(305L))
        assertEquals("00:00", formatClockSeconds(-10L))

        val crossYearWeek = sundayWeekDates(LocalDate(2026, 12, 28))
        assertEquals("Dez / Jan 2027", monthYearHeaderPt(crossYearWeek))
        val midMonthWeek = sundayWeekDates(LocalDate(2026, 12, 14))
        assertEquals("Dezembro 2026", monthYearHeaderPt(midMonthWeek))
    }

    @Test
    fun projectRemainingLabelDistinguishesEmptyFromCompletedProjects() {
        val project = sampleProject()
        val empty = computeProjectProgress(project, emptyList())
        assertEquals("Sem tarefas", formatProjectRemainingLabel(empty))

        val cancelledOnly = computeProjectProgress(
            project,
            listOf(sampleTask("tc", estimatedMinutes = 60, status = TaskStatus.CANCELLED)),
        )
        assertEquals("Sem tarefas", formatProjectRemainingLabel(cancelledOnly))

        val allDone = computeProjectProgress(
            project,
            listOf(sampleTask("td", estimatedMinutes = 60, remainingMinutes = 0, status = TaskStatus.DONE)),
        )
        assertEquals("Tudo concluído", formatProjectRemainingLabel(allDone))

        val active = computeProjectProgress(
            project,
            listOf(sampleTask("ta", estimatedMinutes = 120, remainingMinutes = 90, status = TaskStatus.IN_PROGRESS)),
        )
        assertEquals("1 tarefa · 1h 30min", formatProjectRemainingLabel(active))
    }

    @Test
    fun inFlightGuardPreventsConcurrentDuplicateActionsAndReleasesOnFinish() {
        val guard = InFlightGuard()
        assertTrue(guard.tryAcquire("blk-1"))
        assertFalse(guard.tryAcquire("blk-1"))
        assertTrue(guard.tryAcquire("blk-2"))
        guard.release("blk-1")
        assertTrue(guard.tryAcquire("blk-1"))
    }
}
