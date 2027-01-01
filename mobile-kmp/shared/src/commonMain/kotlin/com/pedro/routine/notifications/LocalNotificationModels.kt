package com.pedro.routine.notifications

import com.pedro.routine.model.BlockKind
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
enum class LocalNotificationKind {
    @SerialName("block_reminder")
    BLOCK_REMINDER,

    @SerialName("morning_briefing")
    MORNING_BRIEFING,

    @SerialName("evening_checkin")
    EVENING_CHECKIN,

    @SerialName("hydration")
    HYDRATION,

    @SerialName("test")
    TEST,
}

@Serializable
data class LocalNotificationPrefs(
    val enabled: Boolean = false,
    @SerialName("block_reminders_enabled") val blockRemindersEnabled: Boolean = true,
    @SerialName("block_lead_minutes") val blockLeadMinutes: Int = 15,
    @SerialName("morning_briefing_enabled") val morningBriefingEnabled: Boolean = true,
    @SerialName("morning_briefing_time") val morningBriefingTime: String = DEFAULT_MORNING_BRIEFING_TIME,
    @SerialName("evening_checkin_enabled") val eveningCheckinEnabled: Boolean = true,
    @SerialName("evening_checkin_time") val eveningCheckinTime: String = DEFAULT_EVENING_CHECKIN_TIME,
) {
    companion object {
        const val DEFAULT_MORNING_BRIEFING_TIME = "07:30"
        const val DEFAULT_EVENING_CHECKIN_TIME = "21:30"
        val LEAD_MINUTE_PRESETS = listOf(5, 10, 15, 30)
        val MORNING_TIME_PRESETS = listOf("06:30", "07:00", "07:30", "08:00", "08:30")
        val EVENING_TIME_PRESETS = listOf("20:30", "21:00", "21:30", "22:00")
    }
}

@Serializable
data class PlannedNotification(
    val id: String,
    @SerialName("request_code") val requestCode: Int,
    val kind: LocalNotificationKind,
    @SerialName("fire_at_epoch_ms") val fireAtEpochMs: Long,
    val title: String,
    val body: String,
    @SerialName("block_id") val blockId: String? = null,
    @SerialName("block_kind") val blockKind: BlockKind? = null,
    @SerialName("block_start_epoch_ms") val blockStartEpochMs: Long? = null,
    @SerialName("block_duration_minutes") val blockDurationMinutes: Int? = null,
    @SerialName("task_id") val taskId: String? = null,
    @SerialName("hydration_cup_ml") val hydrationCupMl: Int? = null,
    val priority: Int = 3,
)

sealed interface PreFireDecision {
    data class Fire(val notification: PlannedNotification) : PreFireDecision
    data class SkipAndReschedule(val reason: String) : PreFireDecision
}
