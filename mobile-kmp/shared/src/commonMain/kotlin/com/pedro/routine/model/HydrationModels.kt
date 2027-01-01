package com.pedro.routine.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class HydrationSettings(
    val enabled: Boolean = true,
    @SerialName("daily_goal_ml") val dailyGoalMl: Int = 2500,
    @SerialName("default_cup_ml") val defaultCupMl: Int = 250,
    @SerialName("reminder_interval_minutes") val reminderIntervalMinutes: Int = 90,
    @SerialName("active_start_minute") val activeStartMinute: Int = 480,
    @SerialName("active_end_minute") val activeEndMinute: Int = 1320,
    @SerialName("respect_sleep_blocks") val respectSleepBlocks: Boolean = true,
    @SerialName("updated_at") val updatedAt: String = "",
)

@Serializable
data class WaterLogEntry(
    val id: String,
    @SerialName("amount_ml") val amountMl: Int,
    @SerialName("logged_at") val loggedAt: String,
    val note: String? = null,
)

@Serializable
data class HydrationDaySummary(
    val date: String,
    @SerialName("total_ml") val totalMl: Int = 0,
    @SerialName("goal_ml") val goalMl: Int = 2500,
    @SerialName("goal_reached") val goalReached: Boolean = false,
    @SerialName("entry_count") val entryCount: Int = 0,
)

@Serializable
data class HydrationStatus(
    val date: String = "",
    val settings: HydrationSettings = HydrationSettings(),
    @SerialName("today_total_ml") val todayTotalMl: Int = 0,
    @SerialName("remaining_ml") val remainingMl: Int = 2500,
    @SerialName("progress_fraction") val progressFraction: Float = 0f,
    @SerialName("goal_reached") val goalReached: Boolean = false,
    @SerialName("current_streak_days") val currentStreakDays: Int = 0,
    @SerialName("last_logged_at") val lastLoggedAt: String? = null,
    @SerialName("next_reminder_at") val nextReminderAt: String? = null,
    @SerialName("today_entries") val todayEntries: List<WaterLogEntry> = emptyList(),
    @SerialName("recent_days") val recentDays: List<HydrationDaySummary> = emptyList(),
)

@Serializable
data class LogWaterRequest(
    @SerialName("amount_ml") val amountMl: Int,
    val note: String? = null,
    @SerialName("logged_at") val loggedAt: String? = null,
)

@Serializable
data class UpdateHydrationSettingsRequest(
    val enabled: Boolean? = null,
    @SerialName("daily_goal_ml") val dailyGoalMl: Int? = null,
    @SerialName("default_cup_ml") val defaultCupMl: Int? = null,
    @SerialName("reminder_interval_minutes") val reminderIntervalMinutes: Int? = null,
    @SerialName("active_start_minute") val activeStartMinute: Int? = null,
    @SerialName("active_end_minute") val activeEndMinute: Int? = null,
    @SerialName("respect_sleep_blocks") val respectSleepBlocks: Boolean? = null,
)

fun formatWaterVolume(ml: Int): String {
    val safe = ml.coerceAtLeast(0)
    return if (safe >= 1000 && safe % 1000 == 0) {
        "${safe / 1000} L"
    } else if (safe >= 1000) {
        val liters = safe / 1000
        val tenths = (safe % 1000) / 100
        val hundredths = (safe % 100) / 10
        if (hundredths == 0) {
            "$liters,${tenths} L"
        } else {
            "$liters,${tenths}${hundredths} L"
        }
    } else {
        "$safe ml"
    }
}

fun hydrationMotivationCopyPt(status: HydrationStatus): String = when {
    status.goalReached && status.currentStreakDays >= 3 ->
        "Meta batida! ${status.currentStreakDays} dias seguidos no ritmo."
    status.goalReached ->
        "Meta do dia concluída — excelente consistência!"
    status.progressFraction >= 0.75f ->
        "Quase lá! Faltam só ${status.remainingMl} ml para fechar o dia."
    status.progressFraction >= 0.40f ->
        "Bom ritmo — continue mantendo o corpo hidratado."
    status.todayTotalMl > 0 ->
        "Ótimo começo! Mais um copo mantém o foco afiado."
    else ->
        "Primeiro gole do dia? Um copo agora já dá a largada."
}
