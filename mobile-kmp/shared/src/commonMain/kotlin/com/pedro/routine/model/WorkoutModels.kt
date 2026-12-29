package com.pedro.routine.model

import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.roundToLong

@Serializable
enum class WorkoutProgramStatus {
    @SerialName("draft")
    DRAFT,

    @SerialName("active")
    ACTIVE,

    @SerialName("archived")
    ARCHIVED,
}

@Serializable
enum class WorkoutMethod {
    @SerialName("warmup")
    WARMUP,

    @SerialName("rep_target")
    REP_TARGET,

    @SerialName("bi_set")
    BI_SET,

    @SerialName("drop_set")
    DROP_SET,

    @SerialName("heavy_light")
    HEAVY_LIGHT,

    @SerialName("pyramid")
    PYRAMID,

    @SerialName("abdominal")
    ABDOMINAL,
}

fun WorkoutMethod.labelPt(): String = when (this) {
    WorkoutMethod.WARMUP -> "AQUECIMENTO"
    WorkoutMethod.REP_TARGET -> "META DE REPETIÇÕES"
    WorkoutMethod.BI_SET -> "BI-SET"
    WorkoutMethod.DROP_SET -> "DROP-SET"
    WorkoutMethod.HEAVY_LIGHT -> "6 PESADAS 12 LEVES"
    WorkoutMethod.PYRAMID -> "PIRÂMIDE"
    WorkoutMethod.ABDOMINAL -> "ABDOMINAL"
}

@Serializable
enum class WorkoutSessionStatus {
    @SerialName("in_progress")
    IN_PROGRESS,

    @SerialName("completed")
    COMPLETED,

    @SerialName("abandoned")
    ABANDONED,
}

@Serializable
enum class WorkoutBlockStatus {
    @SerialName("pending")
    PENDING,

    @SerialName("completed")
    COMPLETED,

    @SerialName("skipped")
    SKIPPED,
}

@Serializable
enum class WorkoutBlockAction {
    @SerialName("complete")
    COMPLETE,

    @SerialName("defer")
    DEFER,

    @SerialName("skip")
    SKIP,

    @SerialName("reopen")
    REOPEN,
}

@Serializable
data class WorkoutProgram(
    val id: String,
    val name: String,
    @SerialName("source_filename") val sourceFilename: String = "",
    @SerialName("total_weeks") val totalWeeks: Int = 1,
    @SerialName("linked_habit_id") val linkedHabitId: String? = null,
    @SerialName("current_template_order") val currentTemplateOrder: Int = 0,
    val status: WorkoutProgramStatus = WorkoutProgramStatus.DRAFT,
    @SerialName("created_at") val createdAt: String = "",
)

@Serializable
data class WorkoutTemplate(
    val id: String,
    @SerialName("program_id") val programId: String,
    @SerialName("week_number") val weekNumber: Int,
    @SerialName("stage_label") val stageLabel: String = "",
    val code: String,
    val title: String,
    @SerialName("order_index") val orderIndex: Int,
    @SerialName("block_count") val blockCount: Int = 0,
)

@Serializable
data class WorkoutBlock(
    val id: String,
    @SerialName("template_id") val templateId: String,
    @SerialName("block_number") val blockNumber: Int,
    val method: WorkoutMethod,
    @SerialName("method_label") val methodLabel: String = "",
    @SerialName("order_index") val orderIndex: Int = 0,
)

@Serializable
data class WorkoutBlockExercise(
    val id: String,
    @SerialName("block_id") val blockId: String,
    @SerialName("order_index") val orderIndex: Int = 0,
    @SerialName("display_name") val displayName: String,
    @SerialName("canonical_key") val canonicalKey: String,
    @SerialName("target_sets") val targetSets: Int? = null,
    @SerialName("target_reps_text") val targetRepsText: String = "",
    @SerialName("prescription_raw") val prescriptionRaw: String = "",
    @SerialName("is_weighted") val isWeighted: Boolean = true,
    @SerialName("video_url") val videoUrl: String? = null,
)

@Serializable
data class WorkoutBlockWithExercises(
    val block: WorkoutBlock,
    val exercises: List<WorkoutBlockExercise> = emptyList(),
)

@Serializable
data class PreviousSetHint(
    @SerialName("set_number") val setNumber: Int,
    @SerialName("weight_kg") val weightKg: Double? = null,
    val reps: Int? = null,
    val note: String = "",
)

@Serializable
data class WorkoutTemplateDetail(
    val template: WorkoutTemplate,
    val blocks: List<WorkoutBlockWithExercises> = emptyList(),
    @SerialName("previous_sets") val previousSets: Map<String, List<PreviousSetHint>> = emptyMap(),
)

@Serializable
data class WorkoutSession(
    val id: String,
    @SerialName("program_id") val programId: String? = null,
    @SerialName("template_id") val templateId: String? = null,
    val title: String,
    @SerialName("week_number") val weekNumber: Int? = null,
    @SerialName("workout_code") val workoutCode: String? = null,
    val status: WorkoutSessionStatus = WorkoutSessionStatus.IN_PROGRESS,
    @SerialName("started_at") val startedAt: String = "",
    @SerialName("finished_at") val finishedAt: String? = null,
    @SerialName("total_blocks") val totalBlocks: Int = 0,
    @SerialName("completed_blocks") val completedBlocks: Int = 0,
    @SerialName("skipped_blocks") val skippedBlocks: Int = 0,
    @SerialName("total_volume_kg") val totalVolumeKg: Double = 0.0,
    @SerialName("pr_count") val prCount: Int = 0,
    @SerialName("linked_time_block_id") val linkedTimeBlockId: String? = null,
    @SerialName("linked_time_block_created") val linkedTimeBlockCreated: Boolean = false,
    val notes: String = "",
)

typealias WorkoutSessionSummary = WorkoutSession

@Serializable
data class WorkoutSessionBlock(
    val id: String,
    @SerialName("session_id") val sessionId: String,
    @SerialName("template_block_id") val templateBlockId: String? = null,
    @SerialName("block_number") val blockNumber: Int,
    val method: WorkoutMethod,
    @SerialName("method_label") val methodLabel: String = "",
    @SerialName("queue_position") val queuePosition: Int = 0,
    val status: WorkoutBlockStatus = WorkoutBlockStatus.PENDING,
    @SerialName("skip_reason") val skipReason: String? = null,
    @SerialName("completed_at") val completedAt: String? = null,
)

@Serializable
data class WorkoutSessionExercise(
    val id: String,
    @SerialName("session_block_id") val sessionBlockId: String,
    @SerialName("order_index") val orderIndex: Int = 0,
    @SerialName("display_name") val displayName: String,
    @SerialName("canonical_key") val canonicalKey: String,
    @SerialName("target_sets") val targetSets: Int? = null,
    @SerialName("target_reps_text") val targetRepsText: String = "",
    @SerialName("prescription_raw") val prescriptionRaw: String = "",
    @SerialName("is_weighted") val isWeighted: Boolean = true,
    @SerialName("video_url") val videoUrl: String? = null,
)

@Serializable
data class WorkoutSetLog(
    val id: String,
    @SerialName("session_id") val sessionId: String,
    @SerialName("session_block_id") val sessionBlockId: String,
    @SerialName("session_exercise_id") val sessionExerciseId: String,
    @SerialName("exercise_canonical_key") val exerciseCanonicalKey: String,
    @SerialName("exercise_display_name") val exerciseDisplayName: String,
    @SerialName("set_number") val setNumber: Int,
    @SerialName("weight_kg") val weightKg: Double? = null,
    val reps: Int? = null,
    val note: String = "",
    val completed: Boolean = false,
    @SerialName("is_pr") val isPr: Boolean = false,
    @SerialName("logged_at") val loggedAt: String = "",
)

@Serializable
data class WorkoutSessionExerciseDetail(
    val exercise: WorkoutSessionExercise,
    val sets: List<WorkoutSetLog> = emptyList(),
    @SerialName("previous_sets") val previousSets: List<PreviousSetHint> = emptyList(),
)

@Serializable
data class WorkoutSessionBlockDetail(
    val block: WorkoutSessionBlock,
    val exercises: List<WorkoutSessionExerciseDetail> = emptyList(),
)

@Serializable
data class WorkoutSessionDetail(
    val session: WorkoutSession,
    val blocks: List<WorkoutSessionBlockDetail> = emptyList(),
)

@Serializable
data class WorkoutConsistency(
    @SerialName("workouts_this_week") val workoutsThisWeek: Int = 0,
    @SerialName("weekly_target") val weeklyTarget: Int = 3,
    @SerialName("trained_today") val trainedToday: Boolean = false,
    @SerialName("full_completion_streak") val fullCompletionStreak: Int = 0,
    @SerialName("completion_rate_30d") val completionRate30d: Double = 0.0,
    @SerialName("total_completed_sessions") val totalCompletedSessions: Int = 0,
    @SerialName("last_session_volume_kg") val lastSessionVolumeKg: Double = 0.0,
)

@Serializable
data class TrackedExerciseSummary(
    @SerialName("canonical_key") val canonicalKey: String,
    @SerialName("display_name") val displayName: String,
    @SerialName("last_weight_kg") val lastWeightKg: Double? = null,
    @SerialName("last_reps") val lastReps: Int? = null,
    @SerialName("best_weight_kg") val bestWeightKg: Double? = null,
    @SerialName("delta_weight_kg") val deltaWeightKg: Double? = null,
    @SerialName("sessions_count") val sessionsCount: Int = 0,
    @SerialName("last_logged_at") val lastLoggedAt: String = "",
)

@Serializable
data class ExerciseHistoryPoint(
    @SerialName("session_id") val sessionId: String,
    @SerialName("session_date") val sessionDate: String,
    @SerialName("started_at") val startedAt: String = "",
    @SerialName("max_weight_kg") val maxWeightKg: Double = 0.0,
    @SerialName("estimated_1rm_kg") val estimated1rmKg: Double = 0.0,
    @SerialName("total_volume_kg") val totalVolumeKg: Double = 0.0,
    val sets: List<WorkoutSetLog> = emptyList(),
)

@Serializable
data class ExerciseHistoryResponse(
    @SerialName("canonical_key") val canonicalKey: String,
    @SerialName("display_name") val displayName: String,
    @SerialName("best_weight_kg") val bestWeightKg: Double? = null,
    @SerialName("best_estimated_1rm_kg") val bestEstimated1rmKg: Double? = null,
    val points: List<ExerciseHistoryPoint> = emptyList(),
)

@Serializable
data class WorkoutProgramPreview(
    val program: WorkoutProgram,
    @SerialName("total_templates") val totalTemplates: Int = 0,
    @SerialName("total_blocks") val totalBlocks: Int = 0,
    @SerialName("total_exercises") val totalExercises: Int = 0,
    @SerialName("youtube_links_count") val youtubeLinksCount: Int = 0,
    val warnings: List<String> = emptyList(),
    @SerialName("suggested_habit_id") val suggestedHabitId: String? = null,
    val templates: List<WorkoutTemplate> = emptyList(),
)

@Serializable
data class WorkoutDashboardResponse(
    @SerialName("active_program") val activeProgram: WorkoutProgram? = null,
    @SerialName("draft_program") val draftProgram: WorkoutProgramPreview? = null,
    @SerialName("next_workout") val nextWorkout: WorkoutTemplateDetail? = null,
    @SerialName("active_session") val activeSession: WorkoutSessionDetail? = null,
    val templates: List<WorkoutTemplate> = emptyList(),
    @SerialName("recent_sessions") val recentSessions: List<WorkoutSession> = emptyList(),
    val consistency: WorkoutConsistency = WorkoutConsistency(),
    @SerialName("tracked_exercises") val trackedExercises: List<TrackedExerciseSummary> = emptyList(),
)

@Serializable
data class WorkoutFinishSummary(
    val session: WorkoutSession,
    @SerialName("is_full_completion") val isFullCompletion: Boolean = false,
    @SerialName("duration_minutes") val durationMinutes: Int = 0,
    @SerialName("workouts_this_week") val workoutsThisWeek: Int = 0,
    @SerialName("weekly_target") val weeklyTarget: Int = 3,
    @SerialName("full_completion_streak") val fullCompletionStreak: Int = 0,
    @SerialName("linked_habit_completed") val linkedHabitCompleted: Boolean = false,
    @SerialName("linked_habit_name") val linkedHabitName: String? = null,
    @SerialName("next_workout_label") val nextWorkoutLabel: String? = null,
)

@Serializable
data class UpsertSetLogRequest(
    @SerialName("session_exercise_id") val sessionExerciseId: String,
    @SerialName("set_number") val setNumber: Int,
    @SerialName("weight_kg") val weightKg: Double? = null,
    val reps: Int? = null,
    val note: String = "",
    val completed: Boolean = true,
)

@Serializable
data class UpsertSetLogResponse(
    @SerialName("set_log") val setLog: WorkoutSetLog,
    val session: WorkoutSession,
)

enum class ExerciseChartMetric(val labelPt: String, val unitPt: String) {
    MAX_WEIGHT("Carga máx", "kg"),
    ESTIMATED_1RM("1RM est.", "kg"),
    VOLUME("Volume", "kg"),
}

// ---------------- Pure Workout Helpers ----------------

private val STRICT_DECIMAL_WEIGHT_REGEX = Regex("^\\d+(?:[.,]\\d+)?$")

fun parseDecimalWeight(input: String): Double? {
    val trimmed = input.trim()
    if (!STRICT_DECIMAL_WEIGHT_REGEX.matches(trimmed)) return null
    val parsed = trimmed.replace(',', '.').toDoubleOrNull() ?: return null
    if (parsed.isNaN() || parsed.isInfinite() || parsed < 0.0) return null
    return parsed
}

fun formatLocalSessionDate(isoTimestamp: String): String {
    val instant = parseInstantOrNull(isoTimestamp)
    if (instant != null) {
        val d = instant.toLocalDateTime(TimeZone.currentSystemDefault()).date
        val dd = d.dayOfMonth.toString().padStart(2, '0')
        val mm = d.monthNumber.toString().padStart(2, '0')
        return "$dd/$mm"
    }
    return formatShortSessionDate(isoTimestamp.take(10))
}

fun formatWeightKg(weight: Double): String {
    if (weight.isNaN() || weight.isInfinite()) return "0"
    val rounded = (weight * 100.0).roundToLong() / 100.0
    val whole = rounded.toLong()
    if (abs(rounded - whole.toDouble()) < 1e-6) {
        return whole.toString()
    }
    val raw = rounded.toString().trimEnd('0').trimEnd('.')
    return raw.replace('.', ',')
}

fun extractLeadingRepsInt(repsText: String): Int? {
    val digits = repsText.trim().takeWhile { it.isDigit() }
    return digits.toIntOrNull()?.takeIf { it > 0 }
}

fun computeRestRemainingSeconds(endsAtEpochMs: Long?, nowEpochMs: Long): Long {
    if (endsAtEpochMs == null) return 0L
    val diffMs = endsAtEpochMs - nowEpochMs
    if (diffMs <= 0L) return 0L
    return ceil(diffMs.toDouble() / 1000.0).toLong()
}

fun selectActiveBlockIndex(blocks: List<WorkoutSessionBlockDetail>): Int {
    if (blocks.isEmpty()) return 0
    val firstPending = blocks.indexOfFirst { it.block.status == WorkoutBlockStatus.PENDING }
    return if (firstPending >= 0) firstPending else blocks.lastIndex
}

fun blockCompletedSetCount(block: WorkoutSessionBlockDetail): Int =
    block.exercises.sumOf { ex -> ex.sets.count { it.completed } }

fun canCompleteBlock(block: WorkoutSessionBlockDetail): Boolean =
    blockCompletedSetCount(block) >= 1

fun isPartialWeightedBlock(block: WorkoutSessionBlockDetail): Boolean {
    val weightedExercises = block.exercises.filter { it.exercise.isWeighted }
    if (weightedExercises.isEmpty()) return false
    val totalPrescribed = weightedExercises.sumOf { (it.exercise.targetSets ?: 1).coerceAtLeast(1) }
    val completed = weightedExercises.sumOf { ex -> ex.sets.count { it.completed } }
    return completed >= 1 && completed < totalPrescribed
}

fun formatShortSessionDate(isoDate: String): String {
    val parts = isoDate.trim().split('-')
    return if (parts.size == 3) "${parts[2]}/${parts[1]}" else isoDate
}

fun extractChartSeries(
    points: List<ExerciseHistoryPoint>,
    metric: ExerciseChartMetric,
): List<Pair<String, Double>> = points.map { pt ->
    val value = when (metric) {
        ExerciseChartMetric.MAX_WEIGHT -> pt.maxWeightKg
        ExerciseChartMetric.ESTIMATED_1RM -> pt.estimated1rmKg
        ExerciseChartMetric.VOLUME -> pt.totalVolumeKg
    }
    formatShortSessionDate(pt.sessionDate) to value
}
