package com.pedro.routine.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
enum class GooglePushMode {
    @SerialName("single_calendar")
    SINGLE_CALENDAR,

    @SerialName("per_project")
    PER_PROJECT,
}

@Serializable
data class GoogleCalendarEntry(
    @SerialName("calendar_id") val calendarId: String,
    val summary: String,
    @SerialName("background_color") val backgroundColor: String? = null,
    @SerialName("is_primary") val isPrimary: Boolean = false,
    @SerialName("access_role") val accessRole: String = "reader",
    @SerialName("linity_owned") val linityOwned: Boolean = false,
    @SerialName("pull_enabled") val pullEnabled: Boolean = false,
)

@Serializable
data class GoogleProjectCalendarMap(
    @SerialName("project_id") val projectId: String,
    @SerialName("google_calendar_id") val googleCalendarId: String,
    @SerialName("auto_created") val autoCreated: Boolean = false,
    @SerialName("is_explicit_override") val isExplicitOverride: Boolean = false,
)

@Serializable
data class GoogleCalendarSettings(
    val enabled: Boolean = true,
    @SerialName("pull_enabled") val pullEnabled: Boolean = true,
    @SerialName("push_enabled") val pushEnabled: Boolean = true,
    @SerialName("push_mode") val pushMode: GooglePushMode = GooglePushMode.SINGLE_CALENDAR,
    @SerialName("default_push_calendar_id") val defaultPushCalendarId: String? = null,
    @SerialName("push_tasks") val pushTasks: Boolean = true,
    @SerialName("push_courses") val pushCourses: Boolean = true,
    @SerialName("push_habits") val pushHabits: Boolean = true,
    @SerialName("push_fixed") val pushFixed: Boolean = true,
    @SerialName("push_sleep") val pushSleep: Boolean = false,
)

@Serializable
data class GoogleCalendarStatus(
    @SerialName("configured_on_server") val configuredOnServer: Boolean = false,
    @SerialName("oauth_client_id") val oauthClientId: String? = null,
    val connected: Boolean = false,
    @SerialName("account_email") val accountEmail: String? = null,
    val settings: GoogleCalendarSettings = GoogleCalendarSettings(),
    val calendars: List<GoogleCalendarEntry> = emptyList(),
    @SerialName("project_maps") val projectMaps: List<GoogleProjectCalendarMap> = emptyList(),
    @SerialName("read_only_block_ids") val readOnlyBlockIds: List<String> = emptyList(),
    @SerialName("last_sync_at") val lastSyncAt: String? = null,
    @SerialName("last_sync_error") val lastSyncError: String? = null,
)

@Serializable
data class ProjectCalendarAssignment(
    @SerialName("project_id") val projectId: String,
    @SerialName("google_calendar_id") val googleCalendarId: String?,
)

data class UpdateGoogleCalendarSettingsRequest(
    val enabled: Boolean? = null,
    val pullEnabled: Boolean? = null,
    val pushEnabled: Boolean? = null,
    val pushMode: GooglePushMode? = null,
    val updateDefaultPushCalendar: Boolean = false,
    val defaultPushCalendarId: String? = null,
    val pushTasks: Boolean? = null,
    val pushCourses: Boolean? = null,
    val pushHabits: Boolean? = null,
    val pushFixed: Boolean? = null,
    val pushSleep: Boolean? = null,
    val pullCalendarIds: List<String>? = null,
    val projectMaps: List<ProjectCalendarAssignment>? = null,
)

@Serializable
data class GoogleAuthUrlResponse(
    @SerialName("auth_url") val authUrl: String,
    @SerialName("redirect_uri") val redirectUri: String = "",
)

@Serializable
data class GoogleSyncSummary(
    @SerialName("pulled_upserted") val pulledUpserted: Int = 0,
    @SerialName("pulled_deleted") val pulledDeleted: Int = 0,
    @SerialName("pushed_created") val pushedCreated: Int = 0,
    @SerialName("pushed_updated") val pushedUpdated: Int = 0,
    @SerialName("pushed_deleted") val pushedDeleted: Int = 0,
    @SerialName("calendar_count") val calendarCount: Int = 0,
    @SerialName("synced_at") val syncedAt: String = "",
)

@Serializable
data class GoogleSyncResponse(
    val summary: GoogleSyncSummary,
    val status: GoogleCalendarStatus,
)

@Serializable
data class DisconnectGoogleCalendarRequest(
    @SerialName("delete_pushed_events") val deletePushedEvents: Boolean = false,
    @SerialName("remove_pulled_blocks") val removePulledBlocks: Boolean = false,
)

@Serializable
data class UpdateTimeBlockRequest(
    val title: String? = null,
    @SerialName("date_local") val dateLocal: String? = null,
    @SerialName("start_hhmm") val startHhmm: String? = null,
    @SerialName("end_hhmm") val endHhmm: String? = null,
    val kind: BlockKind? = null,
)

@Serializable
data class UpdateTimeBlockResponse(
    val block: TimeBlock,
    @SerialName("changeset_id") val changesetId: String? = null,
    @SerialName("summary_pt") val summaryPt: String = "",
    @SerialName("auto_rescheduled") val autoRescheduled: Boolean = false,
)

fun TimeBlock.canEditOrDeleteDirectly(readOnlyBlockIds: Set<String>): Boolean =
    refId == null && id !in readOnlyBlockIds

fun TimeBlock.isGoogleReadOnly(readOnlyBlockIds: Set<String>): Boolean =
    id in readOnlyBlockIds

fun List<GoogleCalendarEntry>.pullableCalendars(): List<GoogleCalendarEntry> =
    filter { !it.linityOwned }

fun List<GoogleCalendarEntry>.writableCalendars(): List<GoogleCalendarEntry> =
    filter { it.accessRole == "owner" || it.accessRole == "writer" }
