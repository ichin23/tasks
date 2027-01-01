package com.pedro.routine.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class PushNotificationPayload(
    val kind: String = "reminder",
    val title: String = "Linity",
    val body: String = "",
    @SerialName("block_id") val blockId: String? = null,
    val priority: Int = 3,
)

@Serializable
data class PushTestResponse(
    val sent: Int = 0,
    @SerialName("removed_stale") val removedStale: Int = 0,
    val failed: Int = 0,
    val errors: List<String> = emptyList(),
)

/**
 * Decodes a UnifiedPush payload emitted by `routine-server`.
 * Falls back gracefully to plain text if a distributor or manual test posts non-JSON content.
 */
fun parsePushNotificationPayload(raw: String): PushNotificationPayload {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) {
        return PushNotificationPayload(title = "Linity", body = "Você tem uma nova notificação.")
    }
    return runCatching {
        RoutineJson.decodeFromString<PushNotificationPayload>(trimmed)
    }.getOrElse {
        PushNotificationPayload(
            kind = "reminder",
            title = "Linity",
            body = trimmed,
            priority = 4,
        )
    }.let { parsed ->
        parsed.copy(
            title = parsed.title.ifBlank { "Linity" },
            body = parsed.body.ifBlank { trimmed },
        )
    }
}
