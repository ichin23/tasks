package com.pedro.routine.model

import kotlinx.datetime.Instant

data class FocusTimerSnapshot(
    val targetSeconds: Long,
    val elapsedSeconds: Long,
    val remainingSeconds: Long,
    val overtimeSeconds: Long,
    val isOvertime: Boolean,
    val progressFraction: Float,
    val primaryClockText: String,
)

fun initialFocusDurationSeconds(
    block: TimeBlock,
    now: Instant,
): Long {
    val start = parseInstantOrNull(block.startAt)
    val end = parseInstantOrNull(block.endAt)
    if (start != null && end != null && now >= start && now < end) {
        val remaining = (end - now).inWholeSeconds
        if (remaining >= 300L) return remaining
    }
    val durationSec = block.durationMinutes() * 60L
    return if (durationSec > 0L) durationSec else 25L * 60L
}

fun computeFocusSnapshot(
    plannedSeconds: Long,
    extraSeconds: Long,
    accumulatedElapsedSeconds: Long,
    runningSinceEpochMs: Long?,
    nowEpochMs: Long,
): FocusTimerSnapshot {
    val target = (plannedSeconds + extraSeconds).coerceAtLeast(60L)
    val liveDelta = if (runningSinceEpochMs != null) {
        ((nowEpochMs - runningSinceEpochMs) / 1000L).coerceAtLeast(0L)
    } else {
        0L
    }
    val elapsed = (accumulatedElapsedSeconds.coerceAtLeast(0L) + liveDelta).coerceAtLeast(0L)
    val isOvertime = elapsed > target
    val remaining = (target - elapsed).coerceAtLeast(0L)
    val overtime = (elapsed - target).coerceAtLeast(0L)
    val progress = (elapsed.toFloat() / target.toFloat()).coerceIn(0f, 1f)
    val clockText = if (isOvertime) {
        "+${formatClockSeconds(overtime)}"
    } else {
        formatClockSeconds(remaining)
    }

    return FocusTimerSnapshot(
        targetSeconds = target,
        elapsedSeconds = elapsed,
        remainingSeconds = remaining,
        overtimeSeconds = overtime,
        isOvertime = isOvertime,
        progressFraction = progress,
        primaryClockText = clockText,
    )
}
