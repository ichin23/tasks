package com.pedro.routine.model

import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.TimeZone
import kotlinx.datetime.plus
import kotlinx.datetime.toLocalDateTime

enum class UrgencyTier(val sortRank: Int) {
    OVERDUE(0),
    URGENT(1),
    UPCOMING(2),
}

data class WidgetTaskItem(
    val taskId: String,
    val title: String,
    val subtitle: String,
    val urgencyTier: UrgencyTier,
    val badgeText: String?,
    val effectivePriority: Priority,
    val nextBlockStartIso: String?,
    val effectiveDeadlineIso: String?,
)

data class WidgetTaskRadarSnapshot(
    val items: List<WidgetTaskItem>,
    val overdueCount: Int,
    val urgentCount: Int,
    val totalPendingCount: Int,
    val headerStatusText: String,
)

private data class RankedWidgetTask(
    val item: WidgetTaskItem,
    val deadlineInstant: Instant?,
    val nextBlockStartInstant: Instant?,
)

/**
 * Computes a prioritized snapshot of pending tasks for the home screen widget.
 *
 * Pure KMP logic: zero Android dependencies so iOS widgets can reuse it verbatim.
 */
fun buildWidgetTaskRadar(
    overview: ScheduleOverview,
    now: Instant,
    timeZone: TimeZone = TimeZone.currentSystemDefault(),
    maxItems: Int = 20,
): WidgetTaskRadarSnapshot {
    val projectsById = overview.projects.associateBy { it.id }
    val today = now.toLocalDateTime(timeZone).date
    val tomorrow = today.plus(1, DateTimeUnit.DAY)
    val weekHorizon = today.plus(7, DateTimeUnit.DAY)

    val taskBlocksByTaskId = overview.blocks
        .asSequence()
        .filter { it.kind == BlockKind.TASK && !it.refId.isNullOrBlank() }
        .groupBy { it.refId!! }

    val pendingTasks = overview.tasks.filter { task ->
        val taskPending = task.status == TaskStatus.TODO || task.status == TaskStatus.IN_PROGRESS
        val projectStatus = projectsById[task.projectId]?.status
        val projectOpen = projectStatus != ProjectStatus.ARCHIVED && projectStatus != ProjectStatus.DONE
        taskPending && projectOpen
    }

    val ranked = pendingTasks.map { task ->
        val project = projectsById[task.projectId]
        val effectivePriority = task.priorityOverride ?: project?.priority ?: Priority.MEDIUM
        val effectiveDeadlineIso = task.deadlineAt?.takeIf { it.isNotBlank() }
            ?: project?.deadlineAt?.takeIf { it.isNotBlank() }
        val deadlineInstant = effectiveDeadlineIso?.let(::parseInstantOrNull)

        val blocksForTask = taskBlocksByTaskId[task.id].orEmpty()
        val nextBlockEntry = blocksForTask
            .mapNotNull { block ->
                if (block.isSkipped ||
                    block.status == BlockStatus.COMPLETED ||
                    block.status == BlockStatus.SKIPPED ||
                    block.status == BlockStatus.MISSED
                ) {
                    return@mapNotNull null
                }
                val start = parseInstantOrNull(block.startAt) ?: return@mapNotNull null
                val end = parseInstantOrNull(block.endAt) ?: return@mapNotNull null
                if (end >= now) block to start else null
            }
            .minByOrNull { it.second }

        val hasUnrecoveredMissedBlock = nextBlockEntry == null &&
            task.remainingMinutes > 0 &&
            blocksForTask.any { block ->
                if (block.isSkipped || block.status == BlockStatus.COMPLETED || block.status == BlockStatus.SKIPPED) {
                    return@any false
                }
                if (block.status == BlockStatus.MISSED) return@any true
                val end = parseInstantOrNull(block.endAt) ?: return@any false
                end < now
            }

        val (tier, badgeText) = classifyUrgency(
            deadlineInstant = deadlineInstant,
            hasUnrecoveredMissedBlock = hasUnrecoveredMissedBlock,
            effectivePriority = effectivePriority,
            now = now,
            today = today,
            tomorrow = tomorrow,
            weekHorizon = weekHorizon,
            timeZone = timeZone,
        )

        val nextSlotLabel = nextBlockEntry?.let { (block, start) ->
            formatScheduledSlotPt(block.startAt, start, today, tomorrow, timeZone)
        }
        val subtitle = buildList {
            project?.name?.trim()?.takeIf { it.isNotEmpty() }?.let(::add)
            val detail = nextSlotLabel ?: formatDurationMinutes(task.remainingMinutes)
            if (detail.isNotBlank()) add(detail)
        }.joinToString(" · ")

        RankedWidgetTask(
            item = WidgetTaskItem(
                taskId = task.id,
                title = task.title.trim(),
                subtitle = subtitle,
                urgencyTier = tier,
                badgeText = badgeText,
                effectivePriority = effectivePriority,
                nextBlockStartIso = nextBlockEntry?.first?.startAt,
                effectiveDeadlineIso = effectiveDeadlineIso,
            ),
            deadlineInstant = deadlineInstant,
            nextBlockStartInstant = nextBlockEntry?.second,
        )
    }

    val sorted = ranked.sortedWith(widgetTaskComparator)
    val overdueCount = sorted.count { it.item.urgencyTier == UrgencyTier.OVERDUE }
    val urgentCount = sorted.count { it.item.urgencyTier == UrgencyTier.URGENT }
    val totalPending = sorted.size

    return WidgetTaskRadarSnapshot(
        items = sorted.take(maxItems.coerceAtLeast(0)).map { it.item },
        overdueCount = overdueCount,
        urgentCount = urgentCount,
        totalPendingCount = totalPending,
        headerStatusText = formatHeaderStatusPt(
            overdueCount = overdueCount,
            urgentCount = urgentCount,
            totalPendingCount = totalPending,
        ),
    )
}

/**
 * Optimistically removes a task (and its non-completed scheduled blocks) from the cached overview
 * so tapping the widget checkbox feels instant before the network round-trip completes.
 */
fun removeTaskOptimistically(overview: ScheduleOverview, taskId: String): ScheduleOverview =
    overview.copy(
        tasks = overview.tasks.map { task ->
            if (task.id == taskId) task.copy(status = TaskStatus.DONE, remainingMinutes = 0) else task
        },
        blocks = overview.blocks.filterNot { block ->
            block.kind == BlockKind.TASK &&
                block.refId == taskId &&
                block.status != BlockStatus.COMPLETED
        },
    )

private fun classifyUrgency(
    deadlineInstant: Instant?,
    hasUnrecoveredMissedBlock: Boolean,
    effectivePriority: Priority,
    now: Instant,
    today: LocalDate,
    tomorrow: LocalDate,
    weekHorizon: LocalDate,
    timeZone: TimeZone,
): Pair<UrgencyTier, String?> {
    if (deadlineInstant != null && deadlineInstant < now) {
        val elapsedHours = (now - deadlineInstant).inWholeHours.coerceAtLeast(0L)
        val elapsedDays = elapsedHours / 24L
        val badge = when {
            elapsedDays >= 1L -> "Atrasada ${elapsedDays}d"
            elapsedHours >= 1L -> "Atrasada ${elapsedHours}h"
            else -> "Atrasada"
        }
        return UrgencyTier.OVERDUE to badge
    }

    if (hasUnrecoveredMissedBlock) {
        return UrgencyTier.OVERDUE to "Bloco perdido"
    }

    if (deadlineInstant != null) {
        val deadlineLocal = deadlineInstant.toLocalDateTime(timeZone)
        val deadlineDate = deadlineLocal.date
        val hhmm = "${deadlineLocal.hour.toString().padStart(2, '0')}:${deadlineLocal.minute.toString().padStart(2, '0')}"

        if (deadlineDate == today) {
            val badge = if (deadlineLocal.hour == 23 && deadlineLocal.minute == 59) "Hoje" else "Hoje $hhmm"
            return UrgencyTier.URGENT to badge
        }

        val hoursUntilDeadline = (deadlineInstant - now).inWholeHours
        if (hoursUntilDeadline in 0L..24L) {
            val badge = if (deadlineDate == tomorrow) "Amanhã $hhmm" else formatShortDayMonth(deadlineDate)
            return UrgencyTier.URGENT to badge
        }

        if (effectivePriority == Priority.CRITICAL) return UrgencyTier.URGENT to "Crítica"
        if (effectivePriority == Priority.HIGH) return UrgencyTier.URGENT to "Alta"

        val upcomingBadge = when {
            deadlineDate == tomorrow -> "Amanhã"
            deadlineDate <= weekHorizon -> formatShortDayMonth(deadlineDate)
            else -> null
        }
        return UrgencyTier.UPCOMING to upcomingBadge
    }

    return when (effectivePriority) {
        Priority.CRITICAL -> UrgencyTier.URGENT to "Crítica"
        Priority.HIGH -> UrgencyTier.URGENT to "Alta"
        else -> UrgencyTier.UPCOMING to null
    }
}

private fun formatScheduledSlotPt(
    startIso: String,
    startInstant: Instant,
    today: LocalDate,
    tomorrow: LocalDate,
    timeZone: TimeZone,
): String {
    val localDate = startInstant.toLocalDateTime(timeZone).date
    val time = formatLocalTime(startIso, timeZone)
    return when (localDate) {
        today -> "Hoje $time"
        tomorrow -> "Amanhã $time"
        else -> "${weekdayShortPt(localDate.dayOfWeek)} $time"
    }
}

private fun formatHeaderStatusPt(
    overdueCount: Int,
    urgentCount: Int,
    totalPendingCount: Int,
): String = when {
    overdueCount == 1 -> "1 atrasada"
    overdueCount > 1 -> "$overdueCount atrasadas"
    urgentCount == 1 -> "1 urgente"
    urgentCount > 1 -> "$urgentCount urgentes"
    totalPendingCount == 1 -> "1 pendente"
    totalPendingCount > 1 -> "$totalPendingCount pendentes"
    else -> "Tudo em dia"
}

private val widgetTaskComparator = Comparator<RankedWidgetTask> { a, b ->
    val tierCmp = a.item.urgencyTier.sortRank.compareTo(b.item.urgencyTier.sortRank)
    if (tierCmp != 0) return@Comparator tierCmp

    when (a.item.urgencyTier) {
        UrgencyTier.OVERDUE -> {
            compareNullableInstantsAsc(a.deadlineInstant, b.deadlineInstant).takeIf { it != 0 }
                ?: b.item.effectivePriority.level.compareTo(a.item.effectivePriority.level).takeIf { it != 0 }
                ?: a.item.title.lowercase().compareTo(b.item.title.lowercase())
        }

        UrgencyTier.URGENT -> {
            compareNullableInstantsAsc(a.deadlineInstant, b.deadlineInstant).takeIf { it != 0 }
                ?: b.item.effectivePriority.level.compareTo(a.item.effectivePriority.level).takeIf { it != 0 }
                ?: compareNullableInstantsAsc(a.nextBlockStartInstant, b.nextBlockStartInstant).takeIf { it != 0 }
                ?: a.item.title.lowercase().compareTo(b.item.title.lowercase())
        }

        UrgencyTier.UPCOMING -> {
            compareNullableInstantsAsc(a.nextBlockStartInstant, b.nextBlockStartInstant).takeIf { it != 0 }
                ?: compareNullableInstantsAsc(a.deadlineInstant, b.deadlineInstant).takeIf { it != 0 }
                ?: b.item.effectivePriority.level.compareTo(a.item.effectivePriority.level).takeIf { it != 0 }
                ?: a.item.title.lowercase().compareTo(b.item.title.lowercase())
        }
    }
}

private fun compareNullableInstantsAsc(a: Instant?, b: Instant?): Int = when {
    a != null && b != null -> a.compareTo(b)
    a != null -> -1
    b != null -> 1
    else -> 0
}
