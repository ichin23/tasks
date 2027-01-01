package com.pedro.routine.network

import com.pedro.routine.model.AppSettings
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.ChatMessageDto
import com.pedro.routine.model.ChatRequest
import com.pedro.routine.model.ChatResponse
import com.pedro.routine.model.CreateMediaItemRequest
import com.pedro.routine.model.CreateProjectRequest
import com.pedro.routine.model.CreateTaskRequest
import com.pedro.routine.model.DisconnectGoogleCalendarRequest
import com.pedro.routine.model.GoogleAuthUrlResponse
import com.pedro.routine.model.GoogleCalendarStatus
import com.pedro.routine.model.GooglePushMode
import com.pedro.routine.model.GoogleSyncResponse
import com.pedro.routine.model.UpdateGoogleCalendarSettingsRequest
import com.pedro.routine.model.UpdateTimeBlockRequest
import com.pedro.routine.model.UpdateTimeBlockResponse
import kotlinx.serialization.json.buildJsonArray
import com.pedro.routine.model.DeleteMediaItemResponse
import com.pedro.routine.model.ExerciseHistoryResponse
import com.pedro.routine.model.HealthResponse
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.LogWaterRequest
import com.pedro.routine.model.MediaItem
import com.pedro.routine.model.MediaKind
import com.pedro.routine.model.MediaListResponse
import com.pedro.routine.model.ParsedTimetable
import com.pedro.routine.model.PendingProposal
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.ProposalActionResponse
import com.pedro.routine.model.PushTestResponse
import com.pedro.routine.model.RecurringHabit
import com.pedro.routine.model.RescheduleResponse
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.SseEvent
import com.pedro.routine.model.Task
import com.pedro.routine.model.UndoResponse
import com.pedro.routine.model.UpdateAppSettingsRequest
import com.pedro.routine.model.UpdateHydrationSettingsRequest
import com.pedro.routine.model.UpdateMediaItemRequest
import com.pedro.routine.model.UpsertHabitRequest
import com.pedro.routine.model.UpsertSetLogRequest
import com.pedro.routine.model.UpsertSetLogResponse
import com.pedro.routine.model.WorkoutBlockAction
import com.pedro.routine.model.WorkoutDashboardResponse
import com.pedro.routine.model.WorkoutFinishSummary
import com.pedro.routine.model.WorkoutProgram
import com.pedro.routine.model.WorkoutProgramPreview
import com.pedro.routine.model.WorkoutSessionDetail
import io.ktor.client.HttpClient
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.HttpTimeoutConfig
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.request.delete
import io.ktor.client.request.forms.MultiPartFormDataContent
import io.ktor.client.request.forms.formData
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.prepareGet
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsChannel
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.Headers
import io.ktor.http.HttpHeaders
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import io.ktor.serialization.kotlinx.json.json
import io.ktor.utils.io.readUTF8Line
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.isActive
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject

sealed interface SseStreamMessage {
    data object Connected : SseStreamMessage
    data class Event(val event: SseEvent) : SseStreamMessage
    data class Disconnected(val reason: String) : SseStreamMessage
}

fun parseSseFrame(frame: String): SseEvent? {
    val dataLines = frame.lineSequence()
        .map { it.trimEnd('\r') }
        .filter { it.startsWith("data:") }
        .map { it.removePrefix("data:").trimStart() }
        .toList()
    if (dataLines.isEmpty()) return null
    return SseEvent.decodeFromJson(dataLines.joinToString("\n"))
}

class RoutineApiClient(
    baseUrl: String,
    token: String,
) {
    private val normalizedBaseUrl = baseUrl.trim().trimEnd('/')
    private val authHeaderValue = "Bearer ${token.trim()}"

    private val client = HttpClient {
        install(ContentNegotiation) {
            json(RoutineJson)
        }
        install(HttpTimeout) {
            connectTimeoutMillis = 12_000
            requestTimeoutMillis = 60_000
            socketTimeoutMillis = 60_000
        }
    }

    private val sseClient = HttpClient {
        install(HttpTimeout) {
            connectTimeoutMillis = 12_000
            requestTimeoutMillis = HttpTimeoutConfig.INFINITE_TIMEOUT_MS
            socketTimeoutMillis = HttpTimeoutConfig.INFINITE_TIMEOUT_MS
        }
    }

    private val uploadClient = HttpClient {
        install(ContentNegotiation) {
            json(RoutineJson)
        }
        install(HttpTimeout) {
            connectTimeoutMillis = 20_000
            requestTimeoutMillis = 180_000
            socketTimeoutMillis = 180_000
        }
    }

    fun close() {
        client.close()
        sseClient.close()
        uploadClient.close()
    }

    suspend fun health(): HealthResponse {
        val resp = client.get("$normalizedBaseUrl/health")
        return decodeOrThrow(resp)
    }

    suspend fun overview(): ScheduleOverview {
        val resp = client.get("$normalizedBaseUrl/api/v1/overview") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun chatHistory(limit: Int = 80): List<ChatMessageDto> {
        val resp = client.get("$normalizedBaseUrl/api/v1/chat/history?limit=$limit") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun sendChat(message: String): ChatResponse {
        val resp = client.post("$normalizedBaseUrl/api/v1/chat") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(ChatRequest(message = message, source = "agent_mobile"))
        }
        return decodeOrThrow(resp)
    }

    suspend fun reschedule(horizonDays: Int = 14): RescheduleResponse {
        val resp = client.post("$normalizedBaseUrl/api/v1/reschedule") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(RescheduleRequest(horizonDays = horizonDays))
        }
        return decodeOrThrow(resp)
    }

    suspend fun undo(changesetId: String? = null): UndoResponse {
        val resp = client.post("$normalizedBaseUrl/api/v1/undo") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(UndoRequest(changesetId = changesetId))
        }
        return decodeOrThrow(resp)
    }

    suspend fun createProject(req: CreateProjectRequest): Project {
        val resp = client.post("$normalizedBaseUrl/api/v1/projects") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun updateProjectPriority(projectId: String, priority: Priority) {
        val resp = client.patch("$normalizedBaseUrl/api/v1/projects/$projectId/priority") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(PriorityPatchRequest(priority = priority))
        }
        ensureSuccess(resp)
    }

    suspend fun createTask(req: CreateTaskRequest): Task {
        val resp = client.post("$normalizedBaseUrl/api/v1/tasks") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun reportTaskProgress(
        taskId: String,
        addActualMinutes: Int = 0,
        delayExtraMinutes: Int? = null,
        markDone: Boolean = false,
        autoReschedule: Boolean = true,
    ) {
        val resp = client.post("$normalizedBaseUrl/api/v1/tasks/$taskId/progress") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(
                TaskProgressRequest(
                    addActualMinutes = addActualMinutes,
                    delayExtraMinutes = delayExtraMinutes,
                    markDone = markDone,
                    autoReschedule = autoReschedule,
                ),
            )
        }
        ensureSuccess(resp)
    }

    suspend fun upsertHabit(req: UpsertHabitRequest): RecurringHabit {
        val resp = client.post("$normalizedBaseUrl/api/v1/habits") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun setBlockLocked(blockId: String, isLocked: Boolean) {
        val resp = client.patch("$normalizedBaseUrl/api/v1/blocks/$blockId/lock") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(BlockLockRequest(isLocked = isLocked))
        }
        ensureSuccess(resp)
    }

    suspend fun setBlockStatus(blockId: String, status: BlockStatus) {
        val resp = client.patch("$normalizedBaseUrl/api/v1/blocks/$blockId/status") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(BlockStatusRequest(status = status))
        }
        ensureSuccess(resp)
    }

    suspend fun importPdf(
        pdfBytes: ByteArray,
        fileName: String,
        hint: String? = null,
    ): PendingProposal {
        val resp = client.post("$normalizedBaseUrl/api/v1/schedule/import-pdf") {
            header(HttpHeaders.Authorization, authHeaderValue)
            setBody(
                MultiPartFormDataContent(
                    formData {
                        append(
                            key = "file",
                            value = pdfBytes,
                            headers = Headers.build {
                                append(HttpHeaders.ContentType, "application/pdf")
                                append(HttpHeaders.ContentDisposition, "filename=\"$fileName\"")
                            },
                        )
                        if (!hint.isNullOrBlank()) {
                            append("hint", hint.trim())
                        }
                    },
                ),
            )
        }
        return decodeOrThrow(resp)
    }

    suspend fun approveProposal(
        proposalId: String,
        timetable: ParsedTimetable? = null,
    ): ProposalActionResponse {
        val resp = client.post("$normalizedBaseUrl/api/v1/proposals/$proposalId/approve") {
            header(HttpHeaders.Authorization, authHeaderValue)
            if (timetable != null) {
                contentType(ContentType.Application.Json)
                setBody(ApproveProposalRequest(timetable = timetable))
            }
        }
        return decodeOrThrow(resp)
    }

    suspend fun rejectProposal(proposalId: String): ProposalActionResponse {
        val resp = client.post("$normalizedBaseUrl/api/v1/proposals/$proposalId/reject") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    // ---------------- Workouts ----------------

    suspend fun workoutDashboard(): WorkoutDashboardResponse {
        val resp = client.get("$normalizedBaseUrl/api/v1/workouts/dashboard") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun uploadWorkoutPdf(
        pdfBytes: ByteArray,
        fileName: String,
    ): WorkoutProgramPreview {
        val resp = uploadClient.post("$normalizedBaseUrl/api/v1/workouts/import-pdf") {
            header(HttpHeaders.Authorization, authHeaderValue)
            setBody(
                MultiPartFormDataContent(
                    formData {
                        append(
                            key = "file",
                            value = pdfBytes,
                            headers = Headers.build {
                                append(HttpHeaders.ContentType, "application/pdf")
                                append(HttpHeaders.ContentDisposition, "filename=\"$fileName\"")
                            },
                        )
                    },
                ),
            )
        }
        return decodeOrThrow(resp)
    }

    suspend fun activateWorkoutProgram(
        programId: String,
        startTemplateOrder: Int? = null,
        linkedHabitId: String? = null,
    ): WorkoutProgram {
        val resp = client.post("$normalizedBaseUrl/api/v1/workouts/programs/$programId/activate") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(
                ActivateProgramBody(
                    startTemplateOrder = startTemplateOrder,
                    linkedHabitId = linkedHabitId,
                ),
            )
        }
        return decodeOrThrow(resp)
    }

    suspend fun updateWorkoutProgramSettings(
        programId: String,
        currentTemplateOrder: Int? = null,
        updateLinkedHabit: Boolean = false,
        linkedHabitId: String? = null,
    ): WorkoutProgram {
        val payload = buildJsonObject {
            if (currentTemplateOrder != null) {
                put("current_template_order", JsonPrimitive(currentTemplateOrder))
            }
            if (updateLinkedHabit) {
                put(
                    "linked_habit_id",
                    if (linkedHabitId != null) JsonPrimitive(linkedHabitId) else JsonNull,
                )
            }
        }
        val resp = client.patch("$normalizedBaseUrl/api/v1/workouts/programs/$programId/settings") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(payload)
        }
        return decodeOrThrow(resp)
    }

    suspend fun deleteWorkoutProgram(programId: String) {
        val resp = client.delete("$normalizedBaseUrl/api/v1/workouts/programs/$programId") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        ensureSuccess(resp)
    }

    suspend fun exerciseHistory(canonicalKey: String): ExerciseHistoryResponse {
        val resp = client.get("$normalizedBaseUrl/api/v1/workouts/exercises/$canonicalKey/history") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun startWorkoutSession(
        templateId: String,
        forceNew: Boolean = false,
    ): WorkoutSessionDetail {
        val resp = client.post("$normalizedBaseUrl/api/v1/workouts/sessions") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(StartSessionBody(templateId = templateId, forceNew = forceNew))
        }
        return decodeOrThrow(resp)
    }

    suspend fun getWorkoutSession(sessionId: String): WorkoutSessionDetail {
        val resp = client.get("$normalizedBaseUrl/api/v1/workouts/sessions/$sessionId") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun upsertWorkoutSet(
        sessionId: String,
        req: UpsertSetLogRequest,
    ): UpsertSetLogResponse {
        val resp = client.put("$normalizedBaseUrl/api/v1/workouts/sessions/$sessionId/sets") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun deleteWorkoutSet(sessionId: String, setId: String): WorkoutSessionDetail {
        val resp = client.delete("$normalizedBaseUrl/api/v1/workouts/sessions/$sessionId/sets/$setId") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun applyWorkoutBlockAction(
        sessionId: String,
        blockId: String,
        action: WorkoutBlockAction,
        skipReason: String? = null,
    ): WorkoutSessionDetail {
        val resp = client.patch("$normalizedBaseUrl/api/v1/workouts/sessions/$sessionId/blocks/$blockId") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(BlockActionBody(action = action, skipReason = skipReason))
        }
        return decodeOrThrow(resp)
    }

    suspend fun finishWorkoutSession(
        sessionId: String,
        abandon: Boolean = false,
        notes: String = "",
    ): WorkoutFinishSummary {
        val resp = client.post("$normalizedBaseUrl/api/v1/workouts/sessions/$sessionId/finish") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(FinishSessionBody(abandon = abandon, notes = notes))
        }
        return decodeOrThrow(resp)
    }

    suspend fun deleteWorkoutSession(sessionId: String) {
        val resp = client.delete("$normalizedBaseUrl/api/v1/workouts/sessions/$sessionId") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        ensureSuccess(resp)
    }

    // ---------------- Media Lists ----------------

    suspend fun listMediaItems(
        kind: MediaKind? = null,
        status: String = "all",
        query: String? = null,
    ): MediaListResponse {
        val resp = client.get("$normalizedBaseUrl/api/v1/media") {
            header(HttpHeaders.Authorization, authHeaderValue)
            url {
                parameters.append("status", status)
                if (kind != null) parameters.append("kind", kind.wire)
                if (!query.isNullOrBlank()) parameters.append("q", query.trim())
            }
        }
        return decodeOrThrow(resp)
    }

    suspend fun createMediaItem(req: CreateMediaItemRequest): MediaItem {
        val resp = client.post("$normalizedBaseUrl/api/v1/media") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun updateMediaItem(id: String, req: UpdateMediaItemRequest): MediaItem {
        val resp = client.patch("$normalizedBaseUrl/api/v1/media/$id") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun deleteMediaItem(id: String): Boolean {
        val resp = client.delete("$normalizedBaseUrl/api/v1/media/$id") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow<DeleteMediaItemResponse>(resp).deleted
    }

    suspend fun hydrationStatus(): HydrationStatus {
        val resp = client.get("$normalizedBaseUrl/api/v1/hydration") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun logWater(req: LogWaterRequest): HydrationStatus {
        val resp = client.post("$normalizedBaseUrl/api/v1/hydration/logs") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun deleteWaterLog(id: String): HydrationStatus {
        val resp = client.delete("$normalizedBaseUrl/api/v1/hydration/logs/$id") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun updateHydrationSettings(req: UpdateHydrationSettingsRequest): HydrationStatus {
        val resp = client.patch("$normalizedBaseUrl/api/v1/hydration/settings") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun appSettings(): AppSettings {
        val resp = client.get("$normalizedBaseUrl/api/v1/settings") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun updateAppSettings(request: UpdateAppSettingsRequest): AppSettings {
        val resp = client.patch("$normalizedBaseUrl/api/v1/settings") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return decodeOrThrow(resp)
    }

    suspend fun registerPushEndpoint(endpoint: String, deviceName: String) {
        val resp = client.post("$normalizedBaseUrl/api/v1/push/register") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(RegisterPushBody(endpoint = endpoint, deviceName = deviceName))
        }
        ensureSuccess(resp)
    }

    suspend fun unregisterPushEndpoint(endpoint: String) {
        val resp = client.delete("$normalizedBaseUrl/api/v1/push/register") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(UnregisterPushBody(endpoint = endpoint))
        }
        ensureSuccess(resp)
    }

    suspend fun sendTestPush(endpoint: String? = null): PushTestResponse {
        val resp = client.post("$normalizedBaseUrl/api/v1/push/test") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(TestPushBody(endpoint = endpoint))
        }
        return decodeOrThrow(resp)
    }

    // ── Google Calendar Integration & Direct Fixed-Block Editing ───────────

    suspend fun googleCalendarStatus(): GoogleCalendarStatus {
        val resp = client.get("$normalizedBaseUrl/api/v1/integrations/google/status") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun createGoogleAuthUrl(): GoogleAuthUrlResponse {
        val resp = client.post("$normalizedBaseUrl/api/v1/integrations/google/auth-url") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun updateGoogleCalendarSettings(
        req: UpdateGoogleCalendarSettingsRequest,
    ): GoogleCalendarStatus {
        val payload = buildJsonObject {
            req.enabled?.let { put("enabled", JsonPrimitive(it)) }
            req.pullEnabled?.let { put("pull_enabled", JsonPrimitive(it)) }
            req.pushEnabled?.let { put("push_enabled", JsonPrimitive(it)) }
            req.pushMode?.let {
                val wire = if (it == GooglePushMode.PER_PROJECT) "per_project" else "single_calendar"
                put("push_mode", JsonPrimitive(wire))
            }
            if (req.updateDefaultPushCalendar) {
                put(
                    "default_push_calendar_id",
                    if (req.defaultPushCalendarId != null) JsonPrimitive(req.defaultPushCalendarId) else JsonNull,
                )
            }
            req.pushTasks?.let { put("push_tasks", JsonPrimitive(it)) }
            req.pushCourses?.let { put("push_courses", JsonPrimitive(it)) }
            req.pushHabits?.let { put("push_habits", JsonPrimitive(it)) }
            req.pushFixed?.let { put("push_fixed", JsonPrimitive(it)) }
            req.pushSleep?.let { put("push_sleep", JsonPrimitive(it)) }
            req.pullCalendarIds?.let { ids ->
                put("pull_calendar_ids", buildJsonArray { ids.forEach { add(JsonPrimitive(it)) } })
            }
            req.projectMaps?.let { maps ->
                put(
                    "project_maps",
                    buildJsonArray {
                        maps.forEach { m ->
                            add(
                                buildJsonObject {
                                    put("project_id", JsonPrimitive(m.projectId))
                                    put(
                                        "google_calendar_id",
                                        if (m.googleCalendarId != null) JsonPrimitive(m.googleCalendarId) else JsonNull,
                                    )
                                },
                            )
                        }
                    },
                )
            }
        }
        val resp = client.patch("$normalizedBaseUrl/api/v1/integrations/google/settings") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(payload)
        }
        return decodeOrThrow(resp)
    }

    suspend fun refreshGoogleCalendars(): GoogleCalendarStatus {
        val resp = client.post("$normalizedBaseUrl/api/v1/integrations/google/calendars/refresh") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun syncGoogleCalendarNow(): GoogleSyncResponse {
        val resp = client.post("$normalizedBaseUrl/api/v1/integrations/google/sync") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        return decodeOrThrow(resp)
    }

    suspend fun disconnectGoogleCalendar(
        req: DisconnectGoogleCalendarRequest,
    ): GoogleCalendarStatus {
        val resp = client.post("$normalizedBaseUrl/api/v1/integrations/google/disconnect") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun updateTimeBlock(
        blockId: String,
        req: UpdateTimeBlockRequest,
    ): UpdateTimeBlockResponse {
        val resp = client.patch("$normalizedBaseUrl/api/v1/blocks/$blockId") {
            header(HttpHeaders.Authorization, authHeaderValue)
            contentType(ContentType.Application.Json)
            setBody(req)
        }
        return decodeOrThrow(resp)
    }

    suspend fun deleteTimeBlock(blockId: String) {
        val resp = client.delete("$normalizedBaseUrl/api/v1/blocks/$blockId") {
            header(HttpHeaders.Authorization, authHeaderValue)
        }
        ensureSuccess(resp)
    }

    /** Resilient SSE stream emitting live events from `/api/v1/events` with automatic reconnect. */
    fun observeSseEvents(): Flow<SseStreamMessage> = flow {
        val url = "$normalizedBaseUrl/api/v1/events"
        while (currentCoroutineContext().isActive) {
            try {
                sseClient.prepareGet(url) {
                    header(HttpHeaders.Authorization, authHeaderValue)
                    header(HttpHeaders.Accept, "text/event-stream")
                }.execute { response ->
                    if (!response.status.isSuccess()) {
                        emit(SseStreamMessage.Disconnected("HTTP ${response.status.value} no SSE"))
                        return@execute
                    }
                    emit(SseStreamMessage.Connected)
                    val channel = response.bodyAsChannel()
                    val frameBuilder = StringBuilder()
                    while (!channel.isClosedForRead && currentCoroutineContext().isActive) {
                        val line = channel.readUTF8Line() ?: break
                        if (line.isEmpty()) {
                            val raw = frameBuilder.toString()
                            frameBuilder.clear()
                            parseSseFrame(raw)?.let { emit(SseStreamMessage.Event(it)) }
                        } else {
                            frameBuilder.append(line).append('\n')
                        }
                    }
                }
            } catch (t: Throwable) {
                emit(SseStreamMessage.Disconnected(t.message ?: "Conexão SSE interrompida"))
            }
            delay(4_000)
        }
    }

    private suspend inline fun <reified T> decodeOrThrow(resp: HttpResponse): T {
        val text = resp.bodyAsText()
        if (!resp.status.isSuccess()) {
            throw IllegalStateException("Servidor retornou HTTP ${resp.status.value}: $text")
        }
        return RoutineJson.decodeFromString(text)
    }

    private suspend fun ensureSuccess(resp: HttpResponse) {
        if (!resp.status.isSuccess()) {
            val text = runCatching { resp.bodyAsText() }.getOrDefault("")
            throw IllegalStateException("Servidor retornou HTTP ${resp.status.value}: $text")
        }
    }

    @Serializable
    private data class RescheduleRequest(
        @SerialName("horizon_days") val horizonDays: Int,
    )

    @Serializable
    private data class UndoRequest(
        @SerialName("changeset_id") val changesetId: String?,
    )

    @Serializable
    private data class PriorityPatchRequest(
        val priority: Priority,
    )

    @Serializable
    private data class TaskProgressRequest(
        @SerialName("add_actual_minutes") val addActualMinutes: Int,
        @SerialName("delay_extra_minutes") val delayExtraMinutes: Int?,
        @SerialName("mark_done") val markDone: Boolean,
        @SerialName("auto_reschedule") val autoReschedule: Boolean,
    )

    @Serializable
    private data class BlockLockRequest(
        @SerialName("is_locked") val isLocked: Boolean,
    )

    @Serializable
    private data class BlockStatusRequest(
        val status: BlockStatus,
    )

    @Serializable
    private data class ApproveProposalRequest(
        val timetable: ParsedTimetable,
    )

    @Serializable
    private data class ActivateProgramBody(
        @SerialName("start_template_order") val startTemplateOrder: Int? = null,
        @SerialName("linked_habit_id") val linkedHabitId: String? = null,
    )

    @Serializable
    private data class StartSessionBody(
        @SerialName("template_id") val templateId: String,
        @SerialName("force_new") val forceNew: Boolean = false,
    )

    @Serializable
    private data class BlockActionBody(
        val action: WorkoutBlockAction,
        @SerialName("skip_reason") val skipReason: String? = null,
    )

    @Serializable
    private data class FinishSessionBody(
        val abandon: Boolean = false,
        val notes: String = "",
    )

    @Serializable
    private data class RegisterPushBody(
        val endpoint: String,
        @SerialName("device_name") val deviceName: String,
    )

    @Serializable
    private data class UnregisterPushBody(
        val endpoint: String,
    )

    @Serializable
    private data class TestPushBody(
        val endpoint: String? = null,
    )
}
