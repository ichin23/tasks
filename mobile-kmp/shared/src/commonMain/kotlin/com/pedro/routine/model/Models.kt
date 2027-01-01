package com.pedro.routine.model

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonClassDiscriminator
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement

@OptIn(ExperimentalSerializationApi::class)
val RoutineJson: Json = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
    explicitNulls = false
    isLenient = true
}

@Serializable
enum class Priority(val level: Int, val shortLabel: String, val labelPt: String) {
    @SerialName("low")
    LOW(1, "P1", "Baixa"),

    @SerialName("medium_low")
    MEDIUM_LOW(2, "P2", "Média-Baixa"),

    @SerialName("medium")
    MEDIUM(3, "P3", "Média"),

    @SerialName("high")
    HIGH(4, "P4", "Alta"),

    @SerialName("critical")
    CRITICAL(5, "P5", "Crítica");

    companion object {
        fun fromLevel(level: Int): Priority = entries.firstOrNull { it.level == level } ?: CRITICAL
    }
}

@Serializable
enum class ProjectStatus {
    @SerialName("active")
    ACTIVE,

    @SerialName("paused")
    PAUSED,

    @SerialName("done")
    DONE,

    @SerialName("archived")
    ARCHIVED,
}

@Serializable
data class Project(
    val id: String,
    val name: String,
    val description: String = "",
    val priority: Priority,
    @SerialName("color_token") val colorToken: String = "primary",
    @SerialName("deadline_at") val deadlineAt: String? = null,
    val status: ProjectStatus = ProjectStatus.ACTIVE,
    @SerialName("created_at") val createdAt: String = "",
)

@Serializable
enum class TaskStatus {
    @SerialName("todo")
    TODO,

    @SerialName("in_progress")
    IN_PROGRESS,

    @SerialName("done")
    DONE,

    @SerialName("cancelled")
    CANCELLED,
}

@Serializable
data class Task(
    val id: String,
    @SerialName("project_id") val projectId: String,
    @SerialName("parent_task_id") val parentTaskId: String? = null,
    val title: String,
    val notes: String = "",
    @SerialName("estimated_minutes") val estimatedMinutes: Int,
    @SerialName("actual_minutes") val actualMinutes: Int = 0,
    @SerialName("remaining_minutes") val remainingMinutes: Int = estimatedMinutes,
    @SerialName("deadline_at") val deadlineAt: String? = null,
    @SerialName("priority_override") val priorityOverride: Priority? = null,
    @SerialName("min_chunk_minutes") val minChunkMinutes: Int = 30,
    @SerialName("max_chunk_minutes") val maxChunkMinutes: Int = 120,
    val status: TaskStatus = TaskStatus.TODO,
    @SerialName("depends_on") val dependsOn: List<String> = emptyList(),
    @SerialName("created_at") val createdAt: String = "",
)

@Serializable
data class TimeWindow(
    @SerialName("start_minute") val startMinute: Int,
    @SerialName("end_minute") val endMinute: Int,
)

@Serializable
data class RecurringHabit(
    val id: String,
    val name: String,
    val priority: Priority,
    @SerialName("duration_minutes") val durationMinutes: Int,
    @SerialName("target_per_week") val targetPerWeek: Int,
    @SerialName("min_per_week") val minPerWeek: Int,
    @SerialName("max_per_day") val maxPerDay: Int = 1,
    @SerialName("allowed_windows") val allowedWindows: List<TimeWindow> = emptyList(),
    @SerialName("preferred_windows") val preferredWindows: List<TimeWindow> = emptyList(),
    @SerialName("color_token") val colorToken: String = "secondary",
    val active: Boolean = true,
    @SerialName("created_at") val createdAt: String = "",
)

@Serializable
data class Course(
    val id: String,
    val code: String,
    val name: String,
    val professor: String = "",
    @SerialName("total_semester_classes") val totalSemesterClasses: Int = 60,
    @SerialName("max_absence_percent") val maxAbsencePercent: Float = 0.25f,
    @SerialName("absences_used") val absencesUsed: Int = 0,
    @SerialName("safety_buffer_classes") val safetyBufferClasses: Int = 1,
    val importance: Int = 3,
    val room: String = "",
)

@Serializable
data class CourseSession(
    val id: String,
    @SerialName("course_id") val courseId: String,
    /** Backend convention: 0 = Monday .. 6 = Sunday */
    val weekday: Int,
    @SerialName("start_minute") val startMinute: Int,
    @SerialName("end_minute") val endMinute: Int,
    @SerialName("absence_weight") val absenceWeight: Int = 2,
    @SerialName("semester_start") val semesterStart: String? = null,
    @SerialName("semester_end") val semesterEnd: String? = null,
)

@Serializable
data class AbsenceBudget(
    @SerialName("max_absences") val maxAbsences: Int,
    val used: Int,
    @SerialName("remaining_total") val remainingTotal: Int,
    @SerialName("remaining_safe") val remainingSafe: Int,
    @SerialName("utilization_pct") val utilizationPct: Float,
)

@Serializable
data class CourseWithBudget(
    val course: Course,
    val sessions: List<CourseSession> = emptyList(),
    val budget: AbsenceBudget,
)

@Serializable
enum class FixedRoutineKind {
    @SerialName("work")
    WORK,

    @SerialName("sleep")
    SLEEP,

    @SerialName("commute")
    COMMUTE,

    @SerialName("meal")
    MEAL,

    @SerialName("personal")
    PERSONAL,
}

@Serializable
data class FixedRoutine(
    val id: String,
    val name: String,
    val kind: FixedRoutineKind,
    /** Backend convention: 0 = Monday .. 6 = Sunday */
    val weekdays: List<Int>,
    @SerialName("start_minute") val startMinute: Int,
    @SerialName("end_minute") val endMinute: Int,
    val active: Boolean = true,
)

@Serializable
enum class BlockKind(val labelPt: String) {
    @SerialName("class")
    CLASS("Aula"),

    @SerialName("work")
    WORK("Trabalho"),

    @SerialName("sleep")
    SLEEP("Sono"),

    @SerialName("task")
    TASK("Tarefa"),

    @SerialName("habit")
    HABIT("Hábito"),

    @SerialName("personal")
    PERSONAL("Rotina"),
}

@Serializable
enum class BlockStatus {
    @SerialName("planned")
    PLANNED,

    @SerialName("in_progress")
    IN_PROGRESS,

    @SerialName("completed")
    COMPLETED,

    @SerialName("missed")
    MISSED,

    @SerialName("skipped")
    SKIPPED,
}

@Serializable
data class TimeBlock(
    val id: String,
    val kind: BlockKind,
    @SerialName("ref_id") val refId: String? = null,
    @SerialName("course_id") val courseId: String? = null,
    val title: String,
    @SerialName("start_at") val startAt: String,
    @SerialName("end_at") val endAt: String,
    @SerialName("is_locked") val isLocked: Boolean = false,
    @SerialName("is_skipped") val isSkipped: Boolean = false,
    @SerialName("absence_weight") val absenceWeight: Int = 0,
    val status: BlockStatus = BlockStatus.PLANNED,
)

@Serializable
data class ClassSkipCandidate(
    @SerialName("course_id") val courseId: String,
    @SerialName("course_name") val courseName: String,
    @SerialName("block_id") val blockId: String,
    @SerialName("start_at") val startAt: String,
    @SerialName("end_at") val endAt: String,
    @SerialName("absence_weight") val absenceWeight: Int,
    @SerialName("absences_used_after") val absencesUsedAfter: Int,
    @SerialName("max_absences") val maxAbsences: Int,
    @SerialName("remaining_safe_skips_after") val remainingSafeSkipsAfter: Int,
    @SerialName("reason_pt") val reasonPt: String,
)

@Serializable
enum class ProposalKind {
    @SerialName("class_skip")
    CLASS_SKIP,

    @SerialName("major_reschedule")
    MAJOR_RESCHEDULE,

    @SerialName("pdf_import")
    PDF_IMPORT,
}

@Serializable
enum class ProposalStatus {
    @SerialName("pending")
    PENDING,

    @SerialName("approved")
    APPROVED,

    @SerialName("rejected")
    REJECTED,

    @SerialName("expired")
    EXPIRED,
}

@Serializable
data class ParsedCourseSession(
    /** Backend convention: 0 = Monday .. 6 = Sunday */
    val weekday: Int,
    @SerialName("start_hhmm") val startHhmm: String,
    @SerialName("end_hhmm") val endHhmm: String,
    @SerialName("absence_weight") val absenceWeight: Int = 2,
)

@Serializable
data class ParsedCourseEntry(
    val code: String,
    val name: String,
    val professor: String = "",
    val room: String = "",
    @SerialName("total_semester_classes") val totalSemesterClasses: Int = 60,
    @SerialName("max_absence_percent") val maxAbsencePercent: Float = 0.25f,
    val sessions: List<ParsedCourseSession> = emptyList(),
)

@Serializable
data class ParsedTimetable(
    @SerialName("semester_label") val semesterLabel: String = "",
    val courses: List<ParsedCourseEntry> = emptyList(),
    val warnings: List<String> = emptyList(),
)

@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonClassDiscriminator("type")
sealed interface ProposalPayload {
    @Serializable
    @SerialName("class_skip")
    data class ClassSkip(
        val candidates: List<ClassSkipCandidate> = emptyList(),
        @SerialName("target_task_ids") val targetTaskIds: List<String> = emptyList(),
    ) : ProposalPayload

    @Serializable
    @SerialName("pdf_import")
    data class PdfImport(
        val timetable: ParsedTimetable,
    ) : ProposalPayload

    @Serializable
    @SerialName("major_reschedule")
    data class MajorReschedule(
        val description: String,
    ) : ProposalPayload
}

@Serializable
data class PendingProposal(
    val id: String,
    val kind: ProposalKind,
    @SerialName("summary_pt") val summaryPt: String,
    val payload: ProposalPayload,
    val status: ProposalStatus = ProposalStatus.PENDING,
    @SerialName("created_at") val createdAt: String = "",
)

@Serializable
data class ChangeSet(
    val id: String,
    val source: String,
    @SerialName("summary_pt") val summaryPt: String,
    @SerialName("before_blocks") val beforeBlocks: List<TimeBlock> = emptyList(),
    @SerialName("after_blocks") val afterBlocks: List<TimeBlock> = emptyList(),
    val reverted: Boolean = false,
    @SerialName("created_at") val createdAt: String = "",
)

// ── API Request / Response DTOs ──────────────────────────────────────────

@Serializable
data class HealthResponse(
    val status: String = "ok",
    @SerialName("llm_provider") val llmProvider: String = "",
    val timestamp: String = "",
)

@Serializable
data class ChatRequest(
    val message: String,
    val source: String = "agent_mobile",
)

@Serializable
data class ChatResponse(
    val reply: String,
    @SerialName("changeset_id") val changesetId: String? = null,
    @SerialName("pending_proposals") val pendingProposals: List<PendingProposal> = emptyList(),
)

@Serializable
data class ChatMessageDto(
    val id: String,
    val source: String,
    val role: String,
    val content: String,
    @SerialName("created_at") val createdAt: String,
)

@Serializable
data class ScheduleOverview(
    @SerialName("generated_at") val generatedAt: String,
    val blocks: List<TimeBlock> = emptyList(),
    val projects: List<Project> = emptyList(),
    val tasks: List<Task> = emptyList(),
    val habits: List<RecurringHabit> = emptyList(),
    val courses: List<CourseWithBudget> = emptyList(),
    @SerialName("fixed_routines") val fixedRoutines: List<FixedRoutine> = emptyList(),
    @SerialName("pending_proposals") val pendingProposals: List<PendingProposal> = emptyList(),
    @SerialName("recent_changesets") val recentChangesets: List<ChangeSet> = emptyList(),
)

@Serializable
data class CreateProjectRequest(
    val name: String,
    val description: String = "",
    val priority: Priority,
    @SerialName("color_token") val colorToken: String = "primary",
    @SerialName("deadline_at") val deadlineAt: String? = null,
)

@Serializable
data class CreateTaskRequest(
    @SerialName("project_id") val projectId: String,
    @SerialName("parent_task_id") val parentTaskId: String? = null,
    val title: String,
    val notes: String = "",
    @SerialName("estimated_minutes") val estimatedMinutes: Int,
    @SerialName("deadline_at") val deadlineAt: String? = null,
    @SerialName("priority_override") val priorityOverride: Priority? = null,
    @SerialName("min_chunk_minutes") val minChunkMinutes: Int = 30,
    @SerialName("max_chunk_minutes") val maxChunkMinutes: Int = 120,
    @SerialName("depends_on") val dependsOn: List<String> = emptyList(),
)

@Serializable
data class UpsertHabitRequest(
    val id: String? = null,
    val name: String,
    val priority: Priority,
    @SerialName("duration_minutes") val durationMinutes: Int,
    @SerialName("target_per_week") val targetPerWeek: Int,
    @SerialName("min_per_week") val minPerWeek: Int,
    @SerialName("max_per_day") val maxPerDay: Int = 1,
    @SerialName("allowed_windows") val allowedWindows: List<TimeWindow>,
    @SerialName("preferred_windows") val preferredWindows: List<TimeWindow> = emptyList(),
    @SerialName("color_token") val colorToken: String = "secondary",
)

@Serializable
data class RescheduleResponse(
    @SerialName("changeset_id") val changesetId: String? = null,
    @SerialName("summary_pt") val summaryPt: String = "",
)

@Serializable
data class UndoResponse(
    val reverted: Boolean = false,
)

@Serializable
data class ProposalActionResponse(
    val approved: Boolean = false,
    val rejected: Boolean = false,
    val message: String = "",
)

// ── Adjacently-tagged SSE Events (matches Rust #[serde(tag = "event", content = "data")]) ──

@Serializable
private data class SseEnvelope(
    val event: String,
    val data: JsonObject,
)

sealed interface SseEvent {
    @Serializable
    data class ScheduleUpdated(
        @SerialName("changeset_id") val changesetId: String? = null,
        @SerialName("summary_pt") val summaryPt: String = "",
    ) : SseEvent

    @Serializable
    data class ProposalCreated(
        val proposal: PendingProposal,
    ) : SseEvent

    @Serializable
    data class ProposalResolved(
        @SerialName("proposal_id") val proposalId: String,
        val approved: Boolean,
    ) : SseEvent

    @Serializable
    data class Reminder(
        @SerialName("block_id") val blockId: String,
        val title: String,
        @SerialName("starts_in_minutes") val startsInMinutes: Long,
    ) : SseEvent

    @Serializable
    data class HydrationUpdated(
        @SerialName("today_total_ml") val todayTotalMl: Int,
        @SerialName("daily_goal_ml") val dailyGoalMl: Int,
        @SerialName("goal_reached") val goalReached: Boolean,
    ) : SseEvent

    @Serializable
    data class SettingsUpdated(
        val settings: AppSettings,
    ) : SseEvent

    @Serializable
    data class GoogleCalendarUpdated(
        val connected: Boolean,
        @SerialName("account_email") val accountEmail: String? = null,
        @SerialName("last_sync_at") val lastSyncAt: String? = null,
        @SerialName("last_sync_error") val lastSyncError: String? = null,
    ) : SseEvent

    companion object {
        fun decodeFromJson(rawJson: String): SseEvent? {
            val env = runCatching { RoutineJson.decodeFromString<SseEnvelope>(rawJson) }.getOrNull()
                ?: return null
            return runCatching {
                when (env.event) {
                    "schedule_updated" -> RoutineJson.decodeFromJsonElement<ScheduleUpdated>(env.data)
                    "proposal_created" -> RoutineJson.decodeFromJsonElement<ProposalCreated>(env.data)
                    "proposal_resolved" -> RoutineJson.decodeFromJsonElement<ProposalResolved>(env.data)
                    "reminder" -> RoutineJson.decodeFromJsonElement<Reminder>(env.data)
                    "hydration_updated" -> RoutineJson.decodeFromJsonElement<HydrationUpdated>(env.data)
                    "settings_updated" -> RoutineJson.decodeFromJsonElement<SettingsUpdated>(env.data)
                    "google_calendar_updated" -> RoutineJson.decodeFromJsonElement<GoogleCalendarUpdated>(env.data)
                    else -> null
                }
            }.getOrNull()
        }
    }
}
