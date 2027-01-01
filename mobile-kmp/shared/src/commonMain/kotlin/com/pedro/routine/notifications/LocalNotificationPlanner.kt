package com.pedro.routine.notifications

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.WorkoutDashboardResponse
import com.pedro.routine.model.parseInstantOrNull
import kotlinx.datetime.DatePeriod
import kotlinx.datetime.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.LocalTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.plus
import kotlinx.datetime.toInstant
import kotlinx.datetime.toLocalDateTime
import kotlin.math.abs
import kotlin.math.roundToInt

private const val MINUTE_MS = 60_000L
private const val HOUR_MS = 3_600_000L
private const val BLOCK_DRIFT_TOLERANCE_MS = 5 * MINUTE_MS

fun isValidHhMm(raw: String): Boolean {
    val trimmed = raw.trim()
    val parts = trimmed.split(":")
    if (parts.size != 2) return false
    val h = parts[0].toIntOrNull() ?: return false
    val m = parts[1].toIntOrNull() ?: return false
    return h in 0..23 && m in 0..59
}

fun parseHhMmOrDefault(raw: String, fallbackHour: Int, fallbackMinute: Int): Pair<Int, Int> {
    val trimmed = raw.trim()
    val parts = trimmed.split(":")
    if (parts.size == 2) {
        val h = parts[0].toIntOrNull()
        val m = parts[1].toIntOrNull()
        if (h != null && m != null && h in 0..23 && m in 0..59) {
            return h to m
        }
    }
    return fallbackHour to fallbackMinute
}

fun deterministicRequestCode(id: String, usedCodes: MutableSet<Int>): Int {
    // 32-bit FNV-1a hash mapped to positive range [1..0x7FFFFFFE]
    var hash = 0x811c9dc5.toInt()
    for (ch in id) {
        hash = hash xor ch.code
        hash *= 0x01000193
    }
    var candidate = (hash and 0x7FFFFFFF).let { if (it == 0 || it == Int.MAX_VALUE) 1 else it }
    while (!usedCodes.add(candidate)) {
        candidate = if (candidate >= Int.MAX_VALUE - 1) 1 else candidate + 1
    }
    return candidate
}

private fun formatTwoDigits(v: Int): String = v.toString().padStart(2, '0')

private fun formatHhMm(instant: Instant, timeZone: TimeZone): String {
    val local = instant.toLocalDateTime(timeZone)
    return "${formatTwoDigits(local.hour)}:${formatTwoDigits(local.minute)}"
}

private fun localDateTimeToEpochMs(date: LocalDate, minuteOfDay: Int, timeZone: TimeZone): Long {
    val clamped = minuteOfDay.coerceIn(0, 1440)
    return if (clamped == 1440) {
        val nextDay = date.plus(DatePeriod(days = 1))
        LocalDateTime(nextDay, LocalTime(0, 0)).toInstant(timeZone).toEpochMilliseconds()
    } else {
        LocalDateTime(date, LocalTime(clamped / 60, clamped % 60)).toInstant(timeZone).toEpochMilliseconds()
    }
}

private fun nextWorkoutSummaryLine(workoutDashboard: WorkoutDashboardResponse?): String? {
    val tpl = workoutDashboard?.nextWorkout?.template ?: return null
    return "🏋️ Na fila: Semana ${tpl.weekNumber} · Treino ${tpl.code} — ${tpl.title}"
}

private fun buildMorningBriefingBody(
    targetDate: LocalDate,
    timeZone: TimeZone,
    overview: ScheduleOverview?,
    workoutDashboard: WorkoutDashboardResponse?,
    modules: FeatureModules,
): String {
    if (overview == null) {
        return "☀️ Bom dia! Abra o Linity para conferir sua agenda de hoje."
    }
    val dayBlocks = overview.blocks
        .filter { b ->
            if (b.isSkipped || b.kind == BlockKind.SLEEP) return@filter false
            val start = parseInstantOrNull(b.startAt) ?: return@filter false
            start.toLocalDateTime(timeZone).date == targetDate
        }
        .sortedBy { parseInstantOrNull(it.startAt)?.toEpochMilliseconds() ?: Long.MAX_VALUE }
        .mapNotNull { b ->
            val start = parseInstantOrNull(b.startAt) ?: return@mapNotNull null
            val end = parseInstantOrNull(b.endAt) ?: return@mapNotNull null
            "• ${formatHhMm(start, timeZone)}–${formatHhMm(end, timeZone)}: ${b.title}"
        }

    val ddMm = "${formatTwoDigits(targetDate.dayOfMonth)}/${formatTwoDigits(targetDate.monthNumber)}"
    val base = if (dayBlocks.isEmpty()) {
        "☀️ Bom dia! Hoje sua agenda está livre. Abra o Linity para definir suas prioridades."
    } else {
        "☀️ Bom dia! Seu plano para hoje ($ddMm):\n${dayBlocks.joinToString("\n")}"
    }

    val workoutLine = if (
        modules.workouts &&
        workoutDashboard?.activeProgram != null &&
        workoutDashboard.consistency.workoutsThisWeek < workoutDashboard.consistency.weeklyTarget
    ) {
        workoutDashboard.nextWorkout?.template?.let { tpl ->
            "\n🏋️ Na fila da academia: Semana ${tpl.weekNumber} · Treino ${tpl.code} (${tpl.title})"
        }
    } else {
        null
    }

    return if (workoutLine != null) base + workoutLine else base
}

private fun formatHydrationBody(
    todayTotalMl: Int,
    dailyGoalMl: Int,
    defaultCupMl: Int,
): String {
    val safeGoal = dailyGoalMl.coerceAtLeast(1)
    val remaining = (safeGoal - todayTotalMl).coerceAtLeast(0)
    return if (todayTotalMl <= 0) {
        "Comece sua hidratação de hoje! Que tal +$defaultCupMl ml agora? Meta: $dailyGoalMl ml."
    } else {
        val pct = ((todayTotalMl.toDouble() / safeGoal.toDouble()) * 100.0).roundToInt().coerceIn(0, 100)
        "Você está em $todayTotalMl / $dailyGoalMl ml ($pct%) — faltam $remaining ml. Que tal +$defaultCupMl ml agora?"
    }
}

private fun extractSleepIntervals(overview: ScheduleOverview?): List<Pair<Long, Long>> =
    overview?.blocks
        .orEmpty()
        .filter { !it.isSkipped && it.kind == BlockKind.SLEEP }
        .mapNotNull { b ->
            val s = parseInstantOrNull(b.startAt)?.toEpochMilliseconds() ?: return@mapNotNull null
            val e = parseInstantOrNull(b.endAt)?.toEpochMilliseconds() ?: return@mapNotNull null
            if (e > s) s to e else null
        }
        .sortedBy { it.first }

private fun skipSleepInterval(candidateMs: Long, sleepIntervals: List<Pair<Long, Long>>): Long {
    var current = candidateMs
    var changed = true
    while (changed) {
        changed = false
        for ((s, e) in sleepIntervals) {
            if (current in s until e) {
                current = e
                changed = true
            }
        }
    }
    return current
}

fun planLocalNotifications(
    nowEpochMs: Long,
    timeZone: TimeZone,
    prefs: LocalNotificationPrefs,
    modules: FeatureModules,
    overview: ScheduleOverview?,
    hydration: HydrationStatus?,
    workoutDashboard: WorkoutDashboardResponse?,
    lastHydrationFiredAtEpochMs: Long? = null,
    horizonHours: Int = 36,
    maxAlarms: Int = 64,
): List<PlannedNotification> {
    if (!prefs.enabled || maxAlarms <= 0 || horizonHours <= 0) return emptyList()

    val horizonEndMs = nowEpochMs + horizonHours * HOUR_MS
    val nowLocal = Instant.fromEpochMilliseconds(nowEpochMs).toLocalDateTime(timeZone)
    val today = nowLocal.date
    val tomorrow = today.plus(DatePeriod(days = 1))

    data class Draft(
        val id: String,
        val kind: LocalNotificationKind,
        val fireAtEpochMs: Long,
        val title: String,
        val body: String,
        val blockId: String? = null,
        val blockKind: BlockKind? = null,
        val blockStartEpochMs: Long? = null,
        val blockDurationMinutes: Int? = null,
        val taskId: String? = null,
        val hydrationCupMl: Int? = null,
        val priority: Int = 3,
    )

    val drafts = mutableListOf<Draft>()

    // 1. Block reminders
    if (prefs.blockRemindersEnabled && overview != null) {
        val leadMin = prefs.blockLeadMinutes.coerceIn(1, 120)
        val leadMs = leadMin * MINUTE_MS
        val linkedHabitId = if (modules.workouts) workoutDashboard?.activeProgram?.linkedHabitId else null
        val trainedToday = if (modules.workouts) workoutDashboard?.consistency?.trainedToday == true else false
        val workoutLine = if (modules.workouts) nextWorkoutSummaryLine(workoutDashboard) else null

        for (block in overview.blocks) {
            if (block.isSkipped || block.status != BlockStatus.PLANNED || block.kind == BlockKind.SLEEP) {
                continue
            }
            val startInstant = parseInstantOrNull(block.startAt) ?: continue
            val endInstant = parseInstantOrNull(block.endAt) ?: continue
            val startMs = startInstant.toEpochMilliseconds()
            val endMs = endInstant.toEpochMilliseconds()
            val blockDate = startInstant.toLocalDateTime(timeZone).date

            val isLinkedGym = block.kind == BlockKind.HABIT &&
                linkedHabitId != null &&
                block.refId == linkedHabitId
            if (isLinkedGym && trainedToday && blockDate == today) {
                continue
            }

            val fireAt = startMs - leadMs
            if (fireAt <= nowEpochMs || fireAt > horizonEndMs) continue

            val durationMin = ((endMs - startMs) / MINUTE_MS).toInt().coerceAtLeast(1)
            val startHhMm = formatHhMm(startInstant, timeZone)
            val endHhMm = formatHhMm(endInstant, timeZone)
            val body = buildString {
                append("⏰ $startHhMm–$endHhMm: ${block.title}")
                if (isLinkedGym && workoutLine != null) {
                    append("\n$workoutLine")
                }
            }

            drafts += Draft(
                id = "block:${block.id}:$startMs",
                kind = LocalNotificationKind.BLOCK_REMINDER,
                fireAtEpochMs = fireAt,
                title = "Em $leadMin min: ${block.title}",
                body = body,
                blockId = block.id,
                blockKind = block.kind,
                blockStartEpochMs = startMs,
                blockDurationMinutes = durationMin,
                taskId = if (block.kind == BlockKind.TASK) block.refId else null,
                priority = 4,
            )
        }
    }

    // 2. Morning briefing
    if (prefs.morningBriefingEnabled) {
        val (mh, mm) = parseHhMmOrDefault(prefs.morningBriefingTime, 7, 30)
        val minuteOfDay = mh * 60 + mm
        for (date in listOf(today, tomorrow)) {
            val fireAt = localDateTimeToEpochMs(date, minuteOfDay, timeZone)
            if (fireAt <= nowEpochMs || fireAt > horizonEndMs) continue
            val ddMm = "${formatTwoDigits(date.dayOfMonth)}/${formatTwoDigits(date.monthNumber)}"
            drafts += Draft(
                id = "morning:$date",
                kind = LocalNotificationKind.MORNING_BRIEFING,
                fireAtEpochMs = fireAt,
                title = "Bom dia — Agenda de $ddMm",
                body = buildMorningBriefingBody(date, timeZone, overview, workoutDashboard, modules),
                priority = 3,
            )
        }
    }

    // 3. Evening check-in
    if (prefs.eveningCheckinEnabled) {
        val (eh, em) = parseHhMmOrDefault(prefs.eveningCheckinTime, 21, 30)
        val minuteOfDay = eh * 60 + em
        for (date in listOf(today, tomorrow)) {
            val fireAt = localDateTimeToEpochMs(date, minuteOfDay, timeZone)
            if (fireAt <= nowEpochMs || fireAt > horizonEndMs) continue
            drafts += Draft(
                id = "evening:$date",
                kind = LocalNotificationKind.EVENING_CHECKIN,
                fireAtEpochMs = fireAt,
                title = "Check-in do fim do dia",
                body = "🌙 Conseguiu fechar os blocos de hoje ou algo atrasou? Conte no app para ajustar amanhã.",
                priority = 3,
            )
        }
    }

    // 4. Smart hydration reminders (deterministic local anchor; ignores server nextReminderAt)
    if (modules.hydration && hydration != null && hydration.settings.enabled) {
        val hs = hydration.settings
        val intervalMs = hs.reminderIntervalMinutes.coerceAtLeast(15) * MINUTE_MS
        val sleepIntervals = if (hs.respectSleepBlocks) extractSleepIntervals(overview) else emptyList()

        // Today's slots (only if goal not reached for today's snapshot)
        val isTodaySnapshot = hydration.date.isBlank() || hydration.date == today.toString()
        val effectiveTodayTotalMl = if (isTodaySnapshot) hydration.todayTotalMl else 0
        val effectiveGoalReached = isTodaySnapshot && hydration.goalReached

        if (!effectiveGoalReached && effectiveTodayTotalMl < hs.dailyGoalMl) {
            val windowStartToday = localDateTimeToEpochMs(today, hs.activeStartMinute, timeZone)
            val windowEndToday = localDateTimeToEpochMs(today, hs.activeEndMinute, timeZone)
            if (windowEndToday > windowStartToday) {
                val lastLoggedTodayMs = hydration.lastLoggedAt
                    ?.let(::parseInstantOrNull)
                    ?.takeIf { it.toLocalDateTime(timeZone).date == today }
                    ?.toEpochMilliseconds()
                val lastFiredTodayMs = lastHydrationFiredAtEpochMs
                    ?.takeIf { Instant.fromEpochMilliseconds(it).toLocalDateTime(timeZone).date == today }
                val lastActivityToday = listOfNotNull(lastLoggedTodayMs, lastFiredTodayMs).maxOrNull()

                var candidate = if (lastActivityToday != null) {
                    maxOf(windowStartToday, lastActivityToday + intervalMs)
                } else {
                    windowStartToday
                }
                if (candidate <= nowEpochMs) {
                    val stepsBehind = ((nowEpochMs - candidate) / intervalMs) + 1L
                    candidate += stepsBehind * intervalMs
                }

                val body = formatHydrationBody(
                    todayTotalMl = effectiveTodayTotalMl,
                    dailyGoalMl = hs.dailyGoalMl,
                    defaultCupMl = hs.defaultCupMl,
                )
                while (candidate < windowEndToday && candidate <= horizonEndMs) {
                    val adjusted = skipSleepInterval(candidate, sleepIntervals)
                    if (adjusted >= windowEndToday || adjusted > horizonEndMs) break
                    if (adjusted > nowEpochMs) {
                        drafts += Draft(
                            id = "hydration:$adjusted",
                            kind = LocalNotificationKind.HYDRATION,
                            fireAtEpochMs = adjusted,
                            title = "💧 Hora de beber água",
                            body = body,
                            hydrationCupMl = hs.defaultCupMl,
                            priority = 3,
                        )
                    }
                    candidate = adjusted + intervalMs
                }
            }
        }

        // Tomorrow's slots within horizon
        val windowStartTomorrow = localDateTimeToEpochMs(tomorrow, hs.activeStartMinute, timeZone)
        val windowEndTomorrow = localDateTimeToEpochMs(tomorrow, hs.activeEndMinute, timeZone)
        if (windowEndTomorrow > windowStartTomorrow) {
            var candidate = windowStartTomorrow
            val tomorrowBody = formatHydrationBody(
                todayTotalMl = 0,
                dailyGoalMl = hs.dailyGoalMl,
                defaultCupMl = hs.defaultCupMl,
            )
            while (candidate < windowEndTomorrow && candidate <= horizonEndMs) {
                val adjusted = skipSleepInterval(candidate, sleepIntervals)
                if (adjusted >= windowEndTomorrow || adjusted > horizonEndMs) break
                if (adjusted > nowEpochMs) {
                    drafts += Draft(
                        id = "hydration:$adjusted",
                        kind = LocalNotificationKind.HYDRATION,
                        fireAtEpochMs = adjusted,
                        title = "💧 Hora de beber água",
                        body = tomorrowBody,
                        hydrationCupMl = hs.defaultCupMl,
                        priority = 3,
                    )
                }
                candidate = adjusted + intervalMs
            }
        }
    }

    val usedCodes = mutableSetOf<Int>()
    return drafts
        .sortedWith(compareBy<Draft> { it.fireAtEpochMs }.thenBy { it.id })
        .take(maxAlarms)
        .map { d ->
            PlannedNotification(
                id = d.id,
                requestCode = deterministicRequestCode(d.id, usedCodes),
                kind = d.kind,
                fireAtEpochMs = d.fireAtEpochMs,
                title = d.title,
                body = d.body,
                blockId = d.blockId,
                blockKind = d.blockKind,
                blockStartEpochMs = d.blockStartEpochMs,
                blockDurationMinutes = d.blockDurationMinutes,
                taskId = d.taskId,
                hydrationCupMl = d.hydrationCupMl,
                priority = d.priority,
            )
        }
}

fun evaluateBlockPreFire(
    planned: PlannedNotification,
    nowEpochMs: Long,
    timeZone: TimeZone,
    freshOverview: ScheduleOverview,
    freshWorkouts: WorkoutDashboardResponse?,
    modules: FeatureModules,
): PreFireDecision {
    val blockId = planned.blockId ?: return PreFireDecision.Fire(planned)
    val block = freshOverview.blocks.firstOrNull { it.id == blockId }
        ?: return PreFireDecision.SkipAndReschedule("block_removed")
    if (block.isSkipped || block.status != BlockStatus.PLANNED) {
        return PreFireDecision.SkipAndReschedule("block_no_longer_planned")
    }
    val startInstant = parseInstantOrNull(block.startAt)
        ?: return PreFireDecision.SkipAndReschedule("invalid_start")
    val expectedStartMs = planned.blockStartEpochMs
    if (expectedStartMs != null && abs(startInstant.toEpochMilliseconds() - expectedStartMs) > BLOCK_DRIFT_TOLERANCE_MS) {
        return PreFireDecision.SkipAndReschedule("block_moved")
    }

    val today = Instant.fromEpochMilliseconds(nowEpochMs).toLocalDateTime(timeZone).date
    val linkedHabitId = if (modules.workouts) freshWorkouts?.activeProgram?.linkedHabitId else null
    val trainedToday = if (modules.workouts) freshWorkouts?.consistency?.trainedToday == true else false
    if (
        block.kind == BlockKind.HABIT &&
        linkedHabitId != null &&
        block.refId == linkedHabitId &&
        trainedToday &&
        startInstant.toLocalDateTime(timeZone).date == today
    ) {
        return PreFireDecision.SkipAndReschedule("gym_already_trained_today")
    }

    return PreFireDecision.Fire(planned)
}

fun evaluateHydrationPreFire(
    planned: PlannedNotification,
    nowEpochMs: Long,
    freshHydration: HydrationStatus,
    freshOverview: ScheduleOverview?,
    modules: FeatureModules,
): PreFireDecision {
    if (!modules.hydration || !freshHydration.settings.enabled) {
        return PreFireDecision.SkipAndReschedule("hydration_disabled")
    }
    if (freshHydration.goalReached || freshHydration.todayTotalMl >= freshHydration.settings.dailyGoalMl) {
        return PreFireDecision.SkipAndReschedule("hydration_goal_reached")
    }

    val intervalMs = freshHydration.settings.reminderIntervalMinutes.coerceAtLeast(15) * MINUTE_MS
    val lastLoggedMs = freshHydration.lastLoggedAt?.let(::parseInstantOrNull)?.toEpochMilliseconds()
    if (lastLoggedMs != null && (nowEpochMs - lastLoggedMs) in (-BLOCK_DRIFT_TOLERANCE_MS) until intervalMs) {
        return PreFireDecision.SkipAndReschedule("water_logged_recently")
    }

    if (freshHydration.settings.respectSleepBlocks) {
        val sleeping = extractSleepIntervals(freshOverview).any { (s, e) -> nowEpochMs in s until e }
        if (sleeping) {
            return PreFireDecision.SkipAndReschedule("sleeping_now")
        }
    }

    val updatedBody = formatHydrationBody(
        todayTotalMl = freshHydration.todayTotalMl,
        dailyGoalMl = freshHydration.settings.dailyGoalMl,
        defaultCupMl = freshHydration.settings.defaultCupMl,
    )
    return PreFireDecision.Fire(
        planned.copy(
            body = updatedBody,
            hydrationCupMl = freshHydration.settings.defaultCupMl,
        ),
    )
}

fun refreshMorningBriefingCopy(
    planned: PlannedNotification,
    timeZone: TimeZone,
    freshOverview: ScheduleOverview,
    freshWorkouts: WorkoutDashboardResponse?,
    modules: FeatureModules,
): PlannedNotification {
    val date = Instant.fromEpochMilliseconds(planned.fireAtEpochMs).toLocalDateTime(timeZone).date
    val freshBody = buildMorningBriefingBody(date, timeZone, freshOverview, freshWorkouts, modules)
    return planned.copy(body = freshBody)
}

fun shouldShowBlockedNotificationBanner(
    hasNotificationPermission: Boolean,
    permanentlyDenied: Boolean,
    notificationsEnabled: Boolean,
): Boolean = !hasNotificationPermission && (permanentlyDenied || notificationsEnabled)
