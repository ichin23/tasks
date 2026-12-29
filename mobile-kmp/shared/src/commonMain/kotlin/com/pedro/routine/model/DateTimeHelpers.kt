package com.pedro.routine.model

import kotlinx.datetime.Clock
import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.DayOfWeek
import kotlinx.datetime.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.minus
import kotlinx.datetime.plus
import kotlinx.datetime.toLocalDateTime

/**
 * Backend weekday convention: 0 = Monday .. 5 = Saturday, 6 = Sunday.
 * UI calendar convention: Sunday first (Dom -> Sáb).
 */
val SUNDAY_FIRST_BACKEND_WEEKDAYS: List<Int> = listOf(6, 0, 1, 2, 3, 4, 5)

fun parseInstantOrNull(iso: String): Instant? = runCatching { Instant.parse(iso) }.getOrNull()

fun parseLocalDateTimeOrNull(
    iso: String,
    timeZone: TimeZone = TimeZone.currentSystemDefault(),
): LocalDateTime? = parseInstantOrNull(iso)?.toLocalDateTime(timeZone)

fun todayLocal(timeZone: TimeZone = TimeZone.currentSystemDefault()): LocalDate =
    Clock.System.now().toLocalDateTime(timeZone).date

fun nowInstant(): Instant = Clock.System.now()

/** Anchors any date to the Sunday of that week (Dom -> Sáb). */
fun sundayWeekStart(date: LocalDate): LocalDate {
    val offsetFromSunday = when (date.dayOfWeek) {
        DayOfWeek.SUNDAY -> 0
        DayOfWeek.MONDAY -> 1
        DayOfWeek.TUESDAY -> 2
        DayOfWeek.WEDNESDAY -> 3
        DayOfWeek.THURSDAY -> 4
        DayOfWeek.FRIDAY -> 5
        DayOfWeek.SATURDAY -> 6
    }
    return date.minus(offsetFromSunday, DateTimeUnit.DAY)
}

/** Returns the 7 dates from Sunday to Saturday for the week offset by [weekOffset] from [anchor]. */
fun sundayWeekDates(anchor: LocalDate, weekOffset: Int = 0): List<LocalDate> {
    val start = sundayWeekStart(anchor).plus(weekOffset * 7, DateTimeUnit.DAY)
    return (0..6).map { start.plus(it, DateTimeUnit.DAY) }
}

/** Converts backend weekday (0=Mon..6=Sun) to Sunday-first UI index (0=Sun..6=Sat). */
fun backendWeekdayToSundayIndex(weekday: Int): Int = (weekday + 1) % 7

fun weekdayShortPtFromBackend(weekday: Int): String = when (weekday) {
    0 -> "Seg"
    1 -> "Ter"
    2 -> "Qua"
    3 -> "Qui"
    4 -> "Sex"
    5 -> "Sáb"
    6 -> "Dom"
    else -> "?"
}

fun weekdayShortPt(dayOfWeek: DayOfWeek): String = when (dayOfWeek) {
    DayOfWeek.SUNDAY -> "Dom"
    DayOfWeek.MONDAY -> "Seg"
    DayOfWeek.TUESDAY -> "Ter"
    DayOfWeek.WEDNESDAY -> "Qua"
    DayOfWeek.THURSDAY -> "Qui"
    DayOfWeek.FRIDAY -> "Sex"
    DayOfWeek.SATURDAY -> "Sáb"
}

fun weekdayFullPt(dayOfWeek: DayOfWeek): String = when (dayOfWeek) {
    DayOfWeek.SUNDAY -> "Domingo"
    DayOfWeek.MONDAY -> "Segunda"
    DayOfWeek.TUESDAY -> "Terça"
    DayOfWeek.WEDNESDAY -> "Quarta"
    DayOfWeek.THURSDAY -> "Quinta"
    DayOfWeek.FRIDAY -> "Sexta"
    DayOfWeek.SATURDAY -> "Sábado"
}

fun monthNamePt(monthNumber: Int): String = when (monthNumber) {
    1 -> "janeiro"
    2 -> "fevereiro"
    3 -> "março"
    4 -> "abril"
    5 -> "maio"
    6 -> "junho"
    7 -> "julho"
    8 -> "agosto"
    9 -> "setembro"
    10 -> "outubro"
    11 -> "novembro"
    else -> "dezembro"
}

/** Formats naturally in PT-BR, e.g. "Segunda, 28 de dezembro". */
fun formatDatePt(date: LocalDate): String =
    "${weekdayFullPt(date.dayOfWeek)}, ${date.dayOfMonth} de ${monthNamePt(date.monthNumber)}"

fun formatShortDayMonth(date: LocalDate): String =
    "${date.dayOfMonth.toString().padStart(2, '0')}/${date.monthNumber.toString().padStart(2, '0')}"

fun formatHhmm(totalMinutes: Int): String {
    val safe = totalMinutes.coerceIn(0, 1440)
    val h = (safe / 60) % 24
    val m = safe % 60
    return "${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}"
}

fun formatLocalTime(
    iso: String,
    timeZone: TimeZone = TimeZone.currentSystemDefault(),
): String {
    val dt = parseLocalDateTimeOrNull(iso, timeZone) ?: return "--:--"
    return "${dt.hour.toString().padStart(2, '0')}:${dt.minute.toString().padStart(2, '0')}"
}

fun formatDurationMinutes(minutes: Int): String {
    val m = minutes.coerceAtLeast(0)
    val hours = m / 60
    val rem = m % 60
    return when {
        hours > 0 && rem > 0 -> "${hours}h ${rem}min"
        hours > 0 -> "${hours}h"
        else -> "${rem}min"
    }
}

fun TimeBlock.durationMinutes(): Int {
    val start = parseInstantOrNull(startAt) ?: return 0
    val end = parseInstantOrNull(endAt) ?: return 0
    return ((end - start).inWholeMinutes).toInt().coerceAtLeast(0)
}

fun TimeBlock.localDate(timeZone: TimeZone = TimeZone.currentSystemDefault()): LocalDate? =
    parseLocalDateTimeOrNull(startAt, timeZone)?.date

fun greetingForHourPt(hour: Int): String = when (hour) {
    in 5..11 -> "Bom dia"
    in 12..17 -> "Boa tarde"
    else -> "Boa noite"
}

fun formatClockSeconds(totalSeconds: Long): String {
    val safe = totalSeconds.coerceAtLeast(0L)
    val h = safe / 3600L
    val m = (safe % 3600L) / 60L
    val s = safe % 60L
    return if (h > 0L) {
        "${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}"
    } else {
        "${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}"
    }
}

fun monthShortPt(monthNumber: Int): String = when (monthNumber) {
    1 -> "Jan"
    2 -> "Fev"
    3 -> "Mar"
    4 -> "Abr"
    5 -> "Mai"
    6 -> "Jun"
    7 -> "Jul"
    8 -> "Ago"
    9 -> "Set"
    10 -> "Out"
    11 -> "Nov"
    else -> "Dez"
}

fun monthYearHeaderPt(weekDates: List<LocalDate>): String {
    if (weekDates.isEmpty()) return ""
    val first = weekDates.first()
    val last = weekDates.last()
    return if (first.monthNumber == last.monthNumber) {
        val full = monthNamePt(first.monthNumber)
            .replaceFirstChar { it.uppercase() }
        "$full ${first.year}"
    } else {
        "${monthShortPt(first.monthNumber)} / ${monthShortPt(last.monthNumber)} ${last.year}"
    }
}

fun minuteOfDayOrNull(
    iso: String,
    timeZone: TimeZone = TimeZone.currentSystemDefault(),
): Int? {
    val dt = parseLocalDateTimeOrNull(iso, timeZone) ?: return null
    return (dt.hour * 60 + dt.minute).coerceIn(0, 1440)
}
