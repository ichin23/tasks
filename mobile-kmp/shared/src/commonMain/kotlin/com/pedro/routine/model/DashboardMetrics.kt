package com.pedro.routine.model

import kotlinx.datetime.LocalDate
import kotlinx.datetime.TimeZone

data class ProjectProgressSummary(
    val project: Project,
    val totalTasks: Int,
    val completedTasks: Int,
    val remainingTasks: Int,
    val estimatedMinutes: Int,
    val completedMinutes: Int,
    val remainingMinutes: Int,
    val progressFraction: Float,
)

data class TodaySummary(
    val completedBlocks: Int,
    val totalBlocks: Int,
    val plannedMinutes: Int,
    val completionFraction: Float,
)

data class HabitWeekProgress(
    val habit: RecurringHabit,
    val completedCount: Int,
    val scheduledCount: Int,
    val targetPerWeek: Int,
)

fun computeProjectProgress(
    project: Project,
    tasks: List<Task>,
): ProjectProgressSummary {
    val activeTasks = tasks.filter { it.status != TaskStatus.CANCELLED }
    val totalTasks = activeTasks.size
    val completedTasks = activeTasks.count { it.status == TaskStatus.DONE }
    val remainingTasks = (totalTasks - completedTasks).coerceAtLeast(0)
    val estimatedMinutes = activeTasks.sumOf { it.estimatedMinutes.coerceAtLeast(0) }
    val completedMinutes = activeTasks.sumOf { task ->
        if (task.status == TaskStatus.DONE) {
            task.estimatedMinutes.coerceAtLeast(0)
        } else {
            (task.estimatedMinutes - task.remainingMinutes).coerceAtLeast(0)
        }
    }
    val remainingMinutes = activeTasks.sumOf { task ->
        if (task.status == TaskStatus.DONE) 0 else task.remainingMinutes.coerceAtLeast(0)
    }
    val progressFraction = if (estimatedMinutes > 0) {
        (completedMinutes.toFloat() / estimatedMinutes.toFloat()).coerceIn(0f, 1f)
    } else if (totalTasks > 0) {
        (completedTasks.toFloat() / totalTasks.toFloat()).coerceIn(0f, 1f)
    } else {
        0f
    }

    return ProjectProgressSummary(
        project = project,
        totalTasks = totalTasks,
        completedTasks = completedTasks,
        remainingTasks = remainingTasks,
        estimatedMinutes = estimatedMinutes,
        completedMinutes = completedMinutes,
        remainingMinutes = remainingMinutes,
        progressFraction = progressFraction,
    )
}

fun computeTodaySummary(
    blocks: List<TimeBlock>,
    date: LocalDate,
    includeSleep: Boolean = false,
    timeZone: TimeZone = TimeZone.currentSystemDefault(),
): TodaySummary {
    val dayBlocks = blocks.filter { block ->
        !block.isSkipped &&
            (includeSleep || block.kind != BlockKind.SLEEP) &&
            block.localDate(timeZone) == date
    }
    val total = dayBlocks.size
    val completed = dayBlocks.count { it.status == BlockStatus.COMPLETED }
    val plannedMinutes = dayBlocks.sumOf { it.durationMinutes() }
    val fraction = if (total > 0) (completed.toFloat() / total.toFloat()).coerceIn(0f, 1f) else 0f

    return TodaySummary(
        completedBlocks = completed,
        totalBlocks = total,
        plannedMinutes = plannedMinutes,
        completionFraction = fraction,
    )
}

fun computeHabitWeekProgress(
    habit: RecurringHabit,
    blocks: List<TimeBlock>,
    weekDates: List<LocalDate>,
    timeZone: TimeZone = TimeZone.currentSystemDefault(),
): HabitWeekProgress {
    val dateSet = weekDates.toSet()
    val relevant = blocks.filter { block ->
        !block.isSkipped &&
            block.kind == BlockKind.HABIT &&
            block.refId == habit.id &&
            block.localDate(timeZone) in dateSet
    }
    val completed = relevant.count { it.status == BlockStatus.COMPLETED }
    val scheduled = relevant.count { it.status == BlockStatus.PLANNED || it.status == BlockStatus.IN_PROGRESS }

    return HabitWeekProgress(
        habit = habit,
        completedCount = completed,
        scheduledCount = scheduled,
        targetPerWeek = habit.targetPerWeek.coerceAtLeast(1),
    )
}

/**
 * Determines whether completing a block session should mark the whole underlying [Task] as DONE.
 * Preserves multi-chunk tasks when remaining minutes exceed the logged session unless explicitly overridden.
 */
fun shouldCompleteWholeTask(
    task: Task?,
    elapsedMinutes: Int,
    explicitOverride: Boolean? = null,
): Boolean {
    if (explicitOverride != null) return explicitOverride
    if (task == null) return true
    return task.remainingMinutes <= elapsedMinutes.coerceAtLeast(1)
}

fun formatProjectRemainingLabel(summary: ProjectProgressSummary): String = when {
    summary.totalTasks == 0 -> "Sem tarefas"
    summary.remainingTasks == 0 -> "Tudo concluído"
    summary.remainingTasks == 1 -> "1 tarefa · ${formatDurationMinutes(summary.remainingMinutes)}"
    else -> "${summary.remainingTasks} tarefas · ${formatDurationMinutes(summary.remainingMinutes)}"
}
