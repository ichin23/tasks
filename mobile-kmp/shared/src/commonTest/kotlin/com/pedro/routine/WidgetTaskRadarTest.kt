package com.pedro.routine

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.ProjectStatus
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.Task
import com.pedro.routine.model.TaskStatus
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.UrgencyTier
import com.pedro.routine.model.buildWidgetTaskRadar
import com.pedro.routine.model.removeTaskOptimistically
import kotlinx.datetime.Instant
import kotlinx.datetime.TimeZone
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class WidgetTaskRadarTest {
    private val tz = TimeZone.of("America/Sao_Paulo") // UTC-3
    private val now = Instant.parse("2026-12-29T18:00:00Z") // 15:00 local

    @Test
    fun ranksOverdueThenUrgentThenUpcomingAndFormatsPtBrHeader() {
        val projects = listOf(
            Project(id = "p-tcc", name = "TCC", priority = Priority.HIGH),
            Project(id = "p-fac", name = "Faculdade", priority = Priority.MEDIUM),
        )
        val tasks = listOf(
            Task(id = "t-up", projectId = "p-fac", title = "Estudar grafos", estimatedMinutes = 90),
            Task(
                id = "t-today",
                projectId = "p-fac",
                title = "Enviar lista",
                estimatedMinutes = 45,
                deadlineAt = "2026-12-29T21:00:00Z", // 18:00 local
            ),
            Task(
                id = "t-old",
                projectId = "p-tcc",
                title = "Entregar capítulo",
                estimatedMinutes = 60,
                deadlineAt = "2026-12-27T18:00:00Z", // 2d ago
            ),
            Task(
                id = "t-done",
                projectId = "p-tcc",
                title = "Já concluída",
                estimatedMinutes = 30,
                status = TaskStatus.DONE,
            ),
        )
        val blocks = listOf(
            TimeBlock(
                id = "b1",
                kind = BlockKind.TASK,
                refId = "t-up",
                title = "Estudar grafos",
                startAt = "2026-12-29T22:30:00Z", // 19:30 local
                endAt = "2026-12-30T00:00:00Z",
            ),
        )
        val radar = buildWidgetTaskRadar(
            overview = ScheduleOverview("2026-12-29T18:00:00Z", blocks, projects, tasks),
            now = now,
            timeZone = tz,
        )

        assertEquals(listOf("t-old", "t-today", "t-up"), radar.items.map { it.taskId })
        assertEquals(UrgencyTier.OVERDUE, radar.items[0].urgencyTier)
        assertEquals("Atrasada 2d", radar.items[0].badgeText)
        assertEquals(UrgencyTier.URGENT, radar.items[1].urgencyTier)
        assertEquals("Hoje 18:00", radar.items[1].badgeText)
        assertEquals(UrgencyTier.UPCOMING, radar.items[2].urgencyTier)
        assertTrue(radar.items[2].subtitle.contains("Hoje 19:30"))
        assertEquals(1, radar.overdueCount)
        assertEquals(1, radar.urgentCount)
        assertEquals(3, radar.totalPendingCount)
        assertEquals("1 atrasada", radar.headerStatusText)
    }

    @Test
    fun inheritsProjectDeadlineWhenTaskDeadlineIsNull() {
        val project = Project(
            id = "p1",
            name = "Sprint",
            priority = Priority.MEDIUM,
            deadlineAt = "2026-12-29T15:00:00Z", // 3h ago
        )
        val task = Task(id = "t1", projectId = "p1", title = "Deploy", estimatedMinutes = 30, deadlineAt = null)
        val radar = buildWidgetTaskRadar(
            overview = ScheduleOverview("2026-12-29T18:00:00Z", emptyList(), listOf(project), listOf(task)),
            now = now,
            timeZone = tz,
        )

        assertEquals(UrgencyTier.OVERDUE, radar.items.single().urgencyTier)
        assertEquals("Atrasada 3h", radar.items.single().badgeText)
    }

    @Test
    fun missedBlockOnlyMarksOverdueWhenNoFutureBlockExists() {
        val project = Project(id = "p1", name = "Estudo", priority = Priority.MEDIUM)
        val tUnrecovered = Task(id = "t1", projectId = "p1", title = "Sem replanejar", estimatedMinutes = 60, remainingMinutes = 60)
        val tRescheduled = Task(id = "t2", projectId = "p1", title = "Reagendada", estimatedMinutes = 60, remainingMinutes = 60)
        val blocks = listOf(
            TimeBlock(
                id = "b1",
                kind = BlockKind.TASK,
                refId = "t1",
                title = "Sem replanejar",
                startAt = "2026-12-29T12:00:00Z",
                endAt = "2026-12-29T13:00:00Z",
                status = BlockStatus.MISSED,
            ),
            TimeBlock(
                id = "b2",
                kind = BlockKind.TASK,
                refId = "t2",
                title = "Reagendada",
                startAt = "2026-12-29T12:00:00Z",
                endAt = "2026-12-29T13:00:00Z",
                status = BlockStatus.PLANNED,
            ),
            TimeBlock(
                id = "b3",
                kind = BlockKind.TASK,
                refId = "t2",
                title = "Reagendada",
                startAt = "2026-12-29T20:00:00Z",
                endAt = "2026-12-29T21:00:00Z",
                status = BlockStatus.PLANNED,
            ),
        )
        val radar = buildWidgetTaskRadar(
            overview = ScheduleOverview("2026-12-29T18:00:00Z", blocks, listOf(project), listOf(tUnrecovered, tRescheduled)),
            now = now,
            timeZone = tz,
        )

        assertEquals(UrgencyTier.OVERDUE, radar.items.first { it.taskId == "t1" }.urgencyTier)
        assertEquals("Bloco perdido", radar.items.first { it.taskId == "t1" }.badgeText)
        assertEquals(UrgencyTier.UPCOMING, radar.items.first { it.taskId == "t2" }.urgencyTier)
    }

    @Test
    fun excludesArchivedAndDoneProjectsAndToleratesMalformedTimestamps() {
        val projects = listOf(
            Project(id = "p-arch", name = "Antigo", priority = Priority.CRITICAL, status = ProjectStatus.ARCHIVED),
            Project(id = "p-done", name = "Concluído", priority = Priority.HIGH, status = ProjectStatus.DONE),
            Project(id = "p-ok", name = "Atual", priority = Priority.LOW),
        )
        val tasks = listOf(
            Task(id = "t-arch", projectId = "p-arch", title = "Ignorar arch", estimatedMinutes = 30),
            Task(id = "t-done-p", projectId = "p-done", title = "Ignorar done", estimatedMinutes = 30),
            Task(id = "t-bad", projectId = "p-ok", title = "Data inválida", estimatedMinutes = 30, deadlineAt = "not-a-date"),
        )
        val radar = buildWidgetTaskRadar(
            overview = ScheduleOverview("2026-12-29T18:00:00Z", emptyList(), projects, tasks),
            now = now,
            timeZone = tz,
        )

        assertEquals(listOf("t-bad"), radar.items.map { it.taskId })
        assertEquals(UrgencyTier.UPCOMING, radar.items.single().urgencyTier)
        assertNull(radar.items.single().badgeText)
    }

    @Test
    fun emptyStateAndOptimisticRemovalWorkCleanly() {
        val project = Project(id = "p1", name = "Casa", priority = Priority.HIGH)
        val task = Task(id = "t1", projectId = "p1", title = "Pagar conta", estimatedMinutes = 15)
        val block = TimeBlock(
            id = "b1",
            kind = BlockKind.TASK,
            refId = "t1",
            title = "Pagar conta",
            startAt = "2026-12-29T19:00:00Z",
            endAt = "2026-12-29T19:15:00Z",
        )
        val overview = ScheduleOverview("2026-12-29T18:00:00Z", listOf(block), listOf(project), listOf(task))

        val updated = removeTaskOptimistically(overview, "t1")
        val radar = buildWidgetTaskRadar(updated, now, tz)

        assertTrue(radar.items.isEmpty())
        assertEquals(0, radar.totalPendingCount)
        assertEquals("Tudo em dia", radar.headerStatusText)
        assertTrue(updated.blocks.isEmpty())
    }

    @Test
    fun tieBreakersAndPluralHeadersFollowSpec() {
        val projects = listOf(
            Project(id = "p-crit", name = "Crítico", priority = Priority.CRITICAL),
            Project(id = "p-high", name = "Alto", priority = Priority.HIGH),
            Project(id = "p-med", name = "Médio", priority = Priority.MEDIUM),
        )
        val tasks = listOf(
            Task(id = "t-high", projectId = "p-high", title = "Alta sem prazo", estimatedMinutes = 30),
            Task(id = "t-crit", projectId = "p-crit", title = "Crítica sem prazo", estimatedMinutes = 30),
            Task(id = "t-today-2359", projectId = "p-med", title = "Prazo fim do dia", estimatedMinutes = 30, deadlineAt = "2026-12-30T02:59:00Z"), // 23:59 local
        )
        val radar = buildWidgetTaskRadar(
            overview = ScheduleOverview("2026-12-29T18:00:00Z", emptyList(), projects, tasks),
            now = now,
            timeZone = tz,
        )

        assertEquals(listOf("t-today-2359", "t-crit", "t-high"), radar.items.map { it.taskId })
        assertEquals("Hoje", radar.items[0].badgeText)
        assertEquals("Crítica", radar.items[1].badgeText)
        assertEquals("Alta", radar.items[2].badgeText)
        assertEquals("3 urgentes", radar.headerStatusText)
    }

    @Test
    fun missedBlockWithFutureEndStillMarksTaskOverdueAndIsNotSelectedAsNextSlot() {
        val project = Project(id = "p1", name = "Estudo", priority = Priority.MEDIUM)
        val task = Task(id = "t1", projectId = "p1", title = "Revisar artigo", estimatedMinutes = 60, remainingMinutes = 60)
        val missedCurrentBlock = TimeBlock(
            id = "b-missed-now",
            kind = BlockKind.TASK,
            refId = "t1",
            title = "Revisar artigo",
            startAt = "2026-12-29T17:30:00Z", // started 30m ago
            endAt = "2026-12-29T19:00:00Z",   // ends 1h from now, already marked MISSED
            status = BlockStatus.MISSED,
        )
        val radar = buildWidgetTaskRadar(
            overview = ScheduleOverview("2026-12-29T18:00:00Z", listOf(missedCurrentBlock), listOf(project), listOf(task)),
            now = now,
            timeZone = tz,
        )

        val item = radar.items.single()
        assertEquals(UrgencyTier.OVERDUE, item.urgencyTier)
        assertEquals("Bloco perdido", item.badgeText)
        assertNull(item.nextBlockStartIso)
    }
}
