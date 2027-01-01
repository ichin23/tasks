package com.pedro.routine.state

import com.pedro.routine.model.AppModule
import com.pedro.routine.model.AppSettings
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.ChatMessageDto
import com.pedro.routine.model.CreateMediaItemRequest
import com.pedro.routine.model.CreateProjectRequest
import com.pedro.routine.model.CreateTaskRequest
import com.pedro.routine.model.DisconnectGoogleCalendarRequest
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.GoogleCalendarStatus
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.UpdateGoogleCalendarSettingsRequest
import com.pedro.routine.model.UpdateTimeBlockRequest
import com.pedro.routine.model.LogWaterRequest
import com.pedro.routine.model.MediaCounts
import com.pedro.routine.model.MediaItem
import com.pedro.routine.model.MediaKind
import com.pedro.routine.model.MediaStatus
import com.pedro.routine.model.OnboardingProbeResult
import com.pedro.routine.model.ParsedTimetable
import com.pedro.routine.model.PendingProposal
import com.pedro.routine.model.Priority
import com.pedro.routine.model.ProposalPayload
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.SseEvent
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.TimeWindow
import com.pedro.routine.model.UpdateAppSettingsRequest
import com.pedro.routine.model.UpdateFeatureModules
import com.pedro.routine.model.UpdateHydrationSettingsRequest
import com.pedro.routine.model.shouldApplyIncomingServerSettings
import com.pedro.routine.model.UpdateMediaItemRequest
import com.pedro.routine.model.UpsertHabitRequest
import com.pedro.routine.model.UpsertSetLogRequest
import com.pedro.routine.model.ExerciseHistoryResponse
import com.pedro.routine.model.WorkoutBlockAction
import com.pedro.routine.model.WorkoutDashboardResponse
import com.pedro.routine.model.WorkoutFinishSummary
import com.pedro.routine.model.WorkoutSessionDetail
import com.pedro.routine.model.WorkoutSessionStatus
import com.pedro.routine.model.WorkoutSetLog
import com.pedro.routine.model.durationMinutes
import com.pedro.routine.model.shouldCompleteWholeTask
import com.pedro.routine.model.todayLocal
import com.pedro.routine.network.RoutineApiClient
import com.pedro.routine.network.SseStreamMessage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.datetime.LocalDate

enum class ConnectionStatus {
    UNCONFIGURED,
    CONNECTING,
    ONLINE,
    OFFLINE,
}

data class BannerFeedback(
    val message: String,
    val isError: Boolean = false,
    val showUndo: Boolean = false,
)

data class RoutineUiState(
    val config: RoutineAppConfig = RoutineAppConfig(),
    val connectionStatus: ConnectionStatus = ConnectionStatus.UNCONFIGURED,
    val llmProvider: String = "",
    val overview: ScheduleOverview? = null,
    val chatMessages: List<ChatMessageDto> = emptyList(),
    val isLoading: Boolean = false,
    val isSendingChat: Boolean = false,
    val isUploadingPdf: Boolean = false,
    val selectedWeekOffset: Int = 0,
    val selectedDate: LocalDate = todayLocal(),
    val editingPdfProposalId: String? = null,
    val editingTimetable: ParsedTimetable? = null,
    val banner: BannerFeedback? = null,
    val workoutDashboard: WorkoutDashboardResponse? = null,
    val activeWorkoutSession: WorkoutSessionDetail? = null,
    val isUploadingWorkoutPdf: Boolean = false,
    val isLoadingExerciseHistory: Boolean = false,
    val selectedExerciseHistory: ExerciseHistoryResponse? = null,
    val editingCompletedSession: WorkoutSessionDetail? = null,
    val workoutFinishSummary: WorkoutFinishSummary? = null,
    val mediaItems: List<MediaItem> = emptyList(),
    val mediaCounts: MediaCounts = MediaCounts(),
    val hydration: HydrationStatus? = null,
    val appSettings: AppSettings? = null,
    val googleCalendarStatus: GoogleCalendarStatus? = null,
    val isSyncingGoogleCalendar: Boolean = false,
) {
    val effectiveAutoReschedule: Boolean
        get() = appSettings?.autoRescheduleEnabled ?: config.autoRescheduleEnabled

    val effectiveModules: FeatureModules
        get() = appSettings?.modules ?: config.modules
}

class InFlightGuard {
    private val activeKeys = mutableSetOf<String>()

    fun tryAcquire(key: String): Boolean = activeKeys.add(key)

    fun release(key: String) {
        activeKeys.remove(key)
    }

    fun isEmpty(): Boolean = activeKeys.isEmpty()
}

class RoutineStore(
    private val storage: ConfigStorage,
    private val scope: CoroutineScope,
) {
    private val _state = MutableStateFlow(RoutineUiState(config = storage.load()))
    val state: StateFlow<RoutineUiState> = _state.asStateFlow()

    private var apiClient: RoutineApiClient? = null
    private var sseJob: Job? = null
    private val inFlightBlocks = InFlightGuard()
    private val inFlightTasks = InFlightGuard()
    private val inFlightWorkoutStart = InFlightGuard()
    private val inFlightWorkoutSets = InFlightGuard()
    private val inFlightMedia = InFlightGuard()

    init {
        val cfg = _state.value.config
        if (cfg.isConfigured) {
            reconnect(cfg)
        }
    }

    fun updateConfig(newConfig: RoutineAppConfig, testAfterSave: Boolean = true) {
        val previousUrl = _state.value.config.serverUrl.trim().trimEnd('/')
        val cleaned = newConfig.copy(
            serverUrl = newConfig.serverUrl.trim().trimEnd('/'),
            authToken = newConfig.authToken.trim(),
        )
        val serverChanged = previousUrl != cleaned.serverUrl || !cleaned.isConfigured
        storage.save(cleaned)
        _state.update {
            if (serverChanged) {
                it.copy(
                    config = cleaned,
                    overview = null,
                    hydration = null,
                    workoutDashboard = null,
                    appSettings = null,
                    googleCalendarStatus = null,
                )
            } else {
                it.copy(config = cleaned)
            }
        }
        if (testAfterSave && cleaned.isConfigured) {
            reconnect(cleaned)
        } else if (!cleaned.isConfigured) {
            disconnect()
            _state.update { it.copy(connectionStatus = ConnectionStatus.UNCONFIGURED) }
        }
    }

    fun toggleDarkTheme() {
        setDarkTheme(!_state.value.config.darkTheme)
    }

    fun setDarkTheme(dark: Boolean) {
        if (_state.value.config.darkTheme == dark) return
        val updated = _state.value.config.copy(darkTheme = dark)
        storage.save(updated)
        _state.update { it.copy(config = updated) }
    }

    fun toggleHideSleepInWeek() {
        val updated = _state.value.config.copy(hideSleepInWeek = !_state.value.config.hideSleepInWeek)
        storage.save(updated)
        _state.update { it.copy(config = updated) }
    }

    fun shiftWeek(delta: Int) {
        _state.update { it.copy(selectedWeekOffset = it.selectedWeekOffset + delta) }
    }

    fun resetToCurrentWeek() {
        _state.update { it.copy(selectedWeekOffset = 0, selectedDate = todayLocal()) }
    }

    fun selectDate(date: LocalDate) {
        _state.update { it.copy(selectedDate = date) }
    }

    fun dismissBanner() {
        _state.update { it.copy(banner = null) }
    }

    fun showError(message: String) {
        _state.update { it.copy(banner = BannerFeedback(message = message, isError = true)) }
    }

    fun refreshAll() {
        val client = apiClient ?: run {
            _state.update {
                it.copy(
                    banner = BannerFeedback(
                        message = "Configure a URL do servidor e o token em Ajustes para sincronizar.",
                        isError = true,
                    ),
                )
            }
            return
        }
        scope.launch {
            _state.update { it.copy(isLoading = true) }
            try {
                val health = client.health()
                val currentCfg = _state.value.config
                // If local offline onboarding/changes are pending upload, never fall back to
                // GET /api/v1/settings on transient PATCH failure — keep pendingSettingsSync = true
                // so the next refresh retries without discarding the user's choices.
                val syncedSettings: AppSettings? = if (currentCfg.pendingSettingsSync) {
                    runCatching {
                        client.updateAppSettings(
                            UpdateAppSettingsRequest(
                                autoRescheduleEnabled = currentCfg.autoRescheduleEnabled,
                                modules = currentCfg.modules.toUpdatePayload(),
                            ),
                        )
                    }.getOrNull()
                } else {
                    runCatching { client.appSettings() }.getOrNull()
                }
                val ov = client.overview()
                val history = runCatching { client.chatHistory(80) }.getOrElse { _state.value.chatMessages }
                val workouts = runCatching { client.workoutDashboard() }.getOrElse { _state.value.workoutDashboard }
                val mediaResp = runCatching { client.listMediaItems(status = "all") }.getOrNull()
                val hydrationResp = runCatching { client.hydrationStatus() }.getOrNull()
                val googleCalResp = runCatching { client.googleCalendarStatus() }.getOrNull()
                val pdfProposal = ov.pendingProposals.firstOrNull { it.payload is ProposalPayload.PdfImport }
                if (syncedSettings != null) {
                    val mergedCfg = _state.value.config.copy(
                        autoRescheduleEnabled = syncedSettings.autoRescheduleEnabled,
                        modules = syncedSettings.modules,
                        pendingSettingsSync = false,
                    )
                    storage.save(mergedCfg)
                }
                _state.update { current ->
                    val refreshedActive = when {
                        current.activeWorkoutSession == null -> null
                        !inFlightWorkoutSets.isEmpty() -> current.activeWorkoutSession
                        else -> workouts?.activeSession
                    }
                    val nextConfig = if (syncedSettings != null) {
                        current.config.copy(
                            autoRescheduleEnabled = syncedSettings.autoRescheduleEnabled,
                            modules = syncedSettings.modules,
                            pendingSettingsSync = false,
                        )
                    } else {
                        current.config
                    }
                    current.copy(
                        config = nextConfig,
                        isLoading = false,
                        connectionStatus = ConnectionStatus.ONLINE,
                        llmProvider = health.llmProvider,
                        overview = ov,
                        chatMessages = history,
                        workoutDashboard = workouts,
                        activeWorkoutSession = refreshedActive,
                        mediaItems = mediaResp?.items ?: current.mediaItems,
                        mediaCounts = mediaResp?.counts ?: current.mediaCounts,
                        hydration = hydrationResp ?: current.hydration,
                        appSettings = syncedSettings ?: current.appSettings,
                        googleCalendarStatus = googleCalResp ?: current.googleCalendarStatus,
                        editingPdfProposalId = current.editingPdfProposalId ?: pdfProposal?.id,
                        editingTimetable = current.editingTimetable
                            ?: (pdfProposal?.payload as? ProposalPayload.PdfImport)?.timetable,
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isLoading = false,
                        connectionStatus = ConnectionStatus.OFFLINE,
                        banner = BannerFeedback(
                            message = "Falha ao sincronizar: ${t.message ?: "servidor inacessível"}",
                            isError = true,
                        ),
                    )
                }
            }
        }
    }

    fun testConnection() {
        val cfg = _state.value.config
        if (!cfg.isConfigured) {
            _state.update {
                it.copy(
                    banner = BannerFeedback("Preencha o endereço Tailscale/LAN e o Bearer Token.", isError = true),
                )
            }
            return
        }
        reconnect(cfg)
    }

    fun sendChat(rawMessage: String) {
        val text = rawMessage.trim()
        if (text.isEmpty() || _state.value.isSendingChat) return
        val client = apiClient ?: run {
            _state.update {
                it.copy(banner = BannerFeedback("Conecte ao servidor em Ajustes antes de conversar.", isError = true))
            }
            return
        }

        val optimistic = ChatMessageDto(
            id = "local-user-${_state.value.chatMessages.size}",
            source = "agent_mobile",
            role = "user",
            content = text,
            createdAt = "",
        )
        _state.update {
            it.copy(
                isSendingChat = true,
                chatMessages = it.chatMessages + optimistic,
                banner = null,
            )
        }

        scope.launch {
            try {
                val resp = client.sendChat(text)
                val history = runCatching { client.chatHistory(80) }.getOrElse {
                    _state.value.chatMessages + ChatMessageDto(
                        id = "local-assistant-${_state.value.chatMessages.size}",
                        source = "agent_mobile",
                        role = "assistant",
                        content = resp.reply,
                        createdAt = "",
                    )
                }
                val ov = runCatching { client.overview() }.getOrNull()
                _state.update { current ->
                    current.copy(
                        isSendingChat = false,
                        chatMessages = history,
                        overview = ov ?: current.overview,
                        banner = if (resp.changesetId != null) {
                            BannerFeedback("Agenda atualizada pelo agente.", showUndo = true)
                        } else {
                            current.banner
                        },
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isSendingChat = false,
                        banner = BannerFeedback("Erro ao falar com o agente: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun rescheduleNow() {
        val client = apiClient ?: return
        scope.launch {
            _state.update { it.copy(isLoading = true) }
            try {
                val res = client.reschedule(14)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        isLoading = false,
                        overview = ov,
                        banner = BannerFeedback(
                            message = res.summaryPt.ifBlank { "Agenda replanejada." },
                            showUndo = true,
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isLoading = false,
                        banner = BannerFeedback("Falha ao replanejar: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun undoLastChange(changesetId: String? = null) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val resp = client.undo(changesetId)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback(
                            if (resp.reverted) "Última alteração desfeita." else "Nenhuma alteração recente para desfazer.",
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao desfazer: ${t.message}", isError = true))
                }
            }
        }
    }

    fun approveProposal(proposal: PendingProposal, timetableOverride: ParsedTimetable? = null) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val resp = client.approveProposal(proposal.id, timetableOverride)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        editingPdfProposalId = if (it.editingPdfProposalId == proposal.id) null else it.editingPdfProposalId,
                        editingTimetable = if (it.editingPdfProposalId == proposal.id) null else it.editingTimetable,
                        banner = BannerFeedback(
                            message = resp.message.ifBlank { "Proposta aprovada." },
                            showUndo = true,
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao aprovar proposta: ${t.message}", isError = true))
                }
            }
        }
    }

    fun rejectProposal(proposalId: String) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val resp = client.rejectProposal(proposalId)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        editingPdfProposalId = if (it.editingPdfProposalId == proposalId) null else it.editingPdfProposalId,
                        editingTimetable = if (it.editingPdfProposalId == proposalId) null else it.editingTimetable,
                        banner = BannerFeedback(resp.message.ifBlank { "Proposta recusada." }),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao recusar proposta: ${t.message}", isError = true))
                }
            }
        }
    }

    fun setBlockLocked(blockId: String, locked: Boolean) {
        val client = apiClient ?: return
        scope.launch {
            try {
                client.setBlockLocked(blockId, locked)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback(if (locked) "Aula travada (exame/obrigatória)." else "Trava removida."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Falha ao atualizar trava: ${t.message}", isError = true))
                }
            }
        }
    }

    fun markBlockStatus(blockId: String, status: BlockStatus) {
        val client = apiClient ?: return
        scope.launch {
            try {
                client.setBlockStatus(blockId, status)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback(
                            when (status) {
                                BlockStatus.COMPLETED -> "Bloco concluído."
                                BlockStatus.MISSED -> "Bloco marcado como atrasado."
                                else -> "Status atualizado."
                            },
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Falha ao atualizar bloco: ${t.message}", isError = true))
                }
            }
        }
    }

    /**
     * Completes a scheduled block session cleanly:
     * 1. Marks the [TimeBlock] COMPLETED first so it stays checked in Today/Week metrics.
     * 2. For TASK blocks, logs elapsed minutes and marks the whole task DONE only when
     *    remaining minutes are satisfied or [completeWholeTask] is explicitly true.
     */
    fun completeBlockSession(
        block: TimeBlock,
        elapsedMinutes: Int = block.durationMinutes(),
        completeWholeTask: Boolean? = null,
    ) {
        val client = apiClient ?: return
        if (!inFlightBlocks.tryAcquire(block.id)) return
        val taskId = block.refId
        val acquiredTask = block.kind == BlockKind.TASK && taskId != null && inFlightTasks.tryAcquire(taskId)
        if (block.kind == BlockKind.TASK && taskId != null && !acquiredTask) {
            inFlightBlocks.release(block.id)
            return
        }
        scope.launch {
            try {
                client.setBlockStatus(block.id, BlockStatus.COMPLETED)
                if (block.kind == BlockKind.TASK && taskId != null) {
                    val linkedTask = _state.value.overview?.tasks?.firstOrNull { it.id == taskId }
                    val logged = elapsedMinutes.coerceAtLeast(1)
                    val markDone = shouldCompleteWholeTask(linkedTask, logged, completeWholeTask)
                    val autoReschedule = _state.value.effectiveAutoReschedule
                    client.reportTaskProgress(
                        taskId = taskId,
                        addActualMinutes = logged,
                        markDone = markDone,
                        autoReschedule = autoReschedule,
                    )
                    val ov = client.overview()
                    _state.update {
                        it.copy(
                            overview = ov,
                            banner = BannerFeedback(
                                message = when {
                                    markDone && autoReschedule -> "Tarefa concluída e agenda ajustada."
                                    markDone -> "Tarefa concluída."
                                    else -> "Sessão concluída (+${logged}min registrados)."
                                },
                                showUndo = autoReschedule,
                            ),
                        )
                    }
                } else {
                    val ov = client.overview()
                    _state.update {
                        it.copy(
                            overview = ov,
                            banner = BannerFeedback("Bloco concluído."),
                        )
                    }
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao concluir bloco: ${t.message}", isError = true))
                }
            } finally {
                inFlightBlocks.release(block.id)
                if (acquiredTask) {
                    inFlightTasks.release(taskId)
                }
            }
        }
    }

    /** Logs partial focus progress on a task without marking its scheduled block completed. */
    fun saveTaskPartialFocus(taskId: String, elapsedMinutes: Int) {
        val client = apiClient ?: return
        if (!inFlightTasks.tryAcquire(taskId)) return
        val logged = elapsedMinutes.coerceAtLeast(1)
        scope.launch {
            try {
                val autoReschedule = _state.value.effectiveAutoReschedule
                client.reportTaskProgress(
                    taskId = taskId,
                    addActualMinutes = logged,
                    markDone = false,
                    autoReschedule = autoReschedule,
                )
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback("+${logged}min salvos na tarefa.", showUndo = autoReschedule),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao salvar progresso: ${t.message}", isError = true))
                }
            } finally {
                inFlightTasks.release(taskId)
            }
        }
    }

    fun reportTaskDone(taskId: String) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val autoReschedule = _state.value.effectiveAutoReschedule
                client.reportTaskProgress(
                    taskId = taskId,
                    markDone = true,
                    autoReschedule = autoReschedule,
                )
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback(
                            message = if (autoReschedule) "Tarefa concluída e agenda ajustada." else "Tarefa concluída.",
                            showUndo = autoReschedule,
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao concluir tarefa: ${t.message}", isError = true))
                }
            }
        }
    }

    fun reportTaskDelay(taskId: String, extraMinutes: Int = 60) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val autoReschedule = _state.value.effectiveAutoReschedule
                client.reportTaskProgress(
                    taskId = taskId,
                    delayExtraMinutes = extraMinutes,
                    autoReschedule = autoReschedule,
                )
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback(
                            message = if (autoReschedule) {
                                "+${extraMinutes}min adicionados e semana replanejada."
                            } else {
                                "+${extraMinutes}min adicionados à tarefa."
                            },
                            showUndo = autoReschedule,
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao registrar atraso: ${t.message}", isError = true))
                }
            }
        }
    }

    fun updateProjectPriority(projectId: String, priority: Priority) {
        val client = apiClient ?: return
        scope.launch {
            try {
                client.updateProjectPriority(projectId, priority)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback("Prioridade atualizada para ${priority.shortLabel} (${priority.labelPt})."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao mudar prioridade: ${t.message}", isError = true))
                }
            }
        }
    }

    fun createProject(name: String, priority: Priority, description: String = "") {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        val client = apiClient ?: return
        scope.launch {
            try {
                client.createProject(
                    CreateProjectRequest(
                        name = trimmed,
                        description = description.trim(),
                        priority = priority,
                    ),
                )
                val ov = client.overview()
                _state.update {
                    it.copy(overview = ov, banner = BannerFeedback("Projeto \"$trimmed\" criado."))
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao criar projeto: ${t.message}", isError = true))
                }
            }
        }
    }

    fun createTask(projectId: String, title: String, estimatedMinutes: Int) {
        val trimmed = title.trim()
        if (trimmed.isEmpty()) return
        val client = apiClient ?: return
        scope.launch {
            try {
                client.createTask(
                    CreateTaskRequest(
                        projectId = projectId,
                        title = trimmed,
                        estimatedMinutes = estimatedMinutes.coerceAtLeast(15),
                    ),
                )
                val autoReschedule = _state.value.effectiveAutoReschedule
                if (autoReschedule) {
                    client.reschedule(14)
                }
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback(
                            message = if (autoReschedule) {
                                "Tarefa \"$trimmed\" encaixada na agenda."
                            } else {
                                "Tarefa \"$trimmed\" criada."
                            },
                            showUndo = autoReschedule,
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao criar tarefa: ${t.message}", isError = true))
                }
            }
        }
    }

    fun createHabit(
        name: String,
        durationMinutes: Int,
        targetPerWeek: Int,
        startMinute: Int = 6 * 60,
        endMinute: Int = 22 * 60,
        priority: Priority = Priority.MEDIUM,
    ) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        val client = apiClient ?: return
        scope.launch {
            try {
                client.upsertHabit(
                    UpsertHabitRequest(
                        name = trimmed,
                        priority = priority,
                        durationMinutes = durationMinutes.coerceAtLeast(15),
                        targetPerWeek = targetPerWeek.coerceIn(1, 7),
                        minPerWeek = (targetPerWeek - 1).coerceAtLeast(1),
                        allowedWindows = listOf(TimeWindow(startMinute, endMinute)),
                    ),
                )
                val autoReschedule = _state.value.effectiveAutoReschedule
                if (autoReschedule) {
                    client.reschedule(14)
                }
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback(
                            message = if (autoReschedule) {
                                "Hábito \"$trimmed\" salvo e agendado."
                            } else {
                                "Hábito \"$trimmed\" salvo."
                            },
                            showUndo = autoReschedule,
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao salvar hábito: ${t.message}", isError = true))
                }
            }
        }
    }

    fun uploadPdfTimetable(pdfBytes: ByteArray, fileName: String, hint: String? = null) {
        val client = apiClient ?: run {
            _state.update {
                it.copy(banner = BannerFeedback("Configure o servidor em Ajustes para importar PDF.", isError = true))
            }
            return
        }
        scope.launch {
            _state.update { it.copy(isUploadingPdf = true, banner = null) }
            try {
                val proposal = client.importPdf(pdfBytes, fileName, hint)
                val ov = client.overview()
                val extracted = (proposal.payload as? ProposalPayload.PdfImport)?.timetable
                _state.update {
                    it.copy(
                        isUploadingPdf = false,
                        overview = ov,
                        editingPdfProposalId = proposal.id,
                        editingTimetable = extracted,
                        banner = BannerFeedback("PDF lido! Revise as matérias e confirme a importação."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isUploadingPdf = false,
                        banner = BannerFeedback("Falha ao ler PDF: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun updateEditingTimetable(updated: ParsedTimetable) {
        _state.update { it.copy(editingTimetable = updated) }
    }

    // ---------------- Workouts ----------------

    fun refreshWorkouts() {
        val client = apiClient ?: return
        scope.launch {
            runCatching { client.workoutDashboard() }.onSuccess { dash ->
                _state.update { current ->
                    val refreshedActive = when {
                        current.activeWorkoutSession == null -> null
                        !inFlightWorkoutSets.isEmpty() -> current.activeWorkoutSession
                        else -> dash.activeSession
                    }
                    current.copy(
                        workoutDashboard = dash,
                        activeWorkoutSession = refreshedActive,
                    )
                }
            }
        }
    }

    fun uploadWorkoutPdf(pdfBytes: ByteArray, fileName: String) {
        val client = apiClient ?: run {
            _state.update {
                it.copy(banner = BannerFeedback("Configure o servidor em Ajustes para importar a ficha.", isError = true))
            }
            return
        }
        scope.launch {
            _state.update { it.copy(isUploadingWorkoutPdf = true, banner = null) }
            try {
                val preview = client.uploadWorkoutPdf(pdfBytes, fileName)
                val dash = runCatching { client.workoutDashboard() }.getOrNull()
                _state.update {
                    it.copy(
                        isUploadingWorkoutPdf = false,
                        workoutDashboard = dash ?: it.workoutDashboard?.copy(draftProgram = preview),
                        banner = BannerFeedback(
                            "Ficha lida! ${preview.program.totalWeeks} semanas · ${preview.totalTemplates} treinos. Revise e ative.",
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isUploadingWorkoutPdf = false,
                        banner = BannerFeedback("Erro ao ler ficha PDF: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun activateWorkoutProgram(
        programId: String,
        startTemplateOrder: Int? = null,
        linkedHabitId: String? = null,
    ) {
        val client = apiClient ?: return
        scope.launch {
            try {
                client.activateWorkoutProgram(programId, startTemplateOrder, linkedHabitId)
                val dash = client.workoutDashboard()
                _state.update {
                    it.copy(
                        workoutDashboard = dash,
                        banner = BannerFeedback("Ficha de treino ativada!"),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao ativar ficha: ${t.message}", isError = true))
                }
            }
        }
    }

    fun updateWorkoutProgramSettings(
        programId: String,
        currentTemplateOrder: Int? = null,
        updateLinkedHabit: Boolean = false,
        linkedHabitId: String? = null,
    ) {
        val client = apiClient ?: return
        scope.launch {
            try {
                client.updateWorkoutProgramSettings(
                    programId = programId,
                    currentTemplateOrder = currentTemplateOrder,
                    updateLinkedHabit = updateLinkedHabit,
                    linkedHabitId = linkedHabitId,
                )
                val dash = client.workoutDashboard()
                _state.update {
                    it.copy(
                        workoutDashboard = dash,
                        banner = BannerFeedback("Configurações de treino atualizadas."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao atualizar treino: ${t.message}", isError = true))
                }
            }
        }
    }

    fun deleteWorkoutProgram(programId: String) {
        val client = apiClient ?: return
        scope.launch {
            try {
                client.deleteWorkoutProgram(programId)
                val dash = client.workoutDashboard()
                _state.update {
                    it.copy(
                        workoutDashboard = dash,
                        banner = BannerFeedback("Ficha removida."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao remover ficha: ${t.message}", isError = true))
                }
            }
        }
    }

    fun startWorkoutSession(templateId: String, forceNew: Boolean = false) {
        val client = apiClient ?: return
        if (!inFlightWorkoutStart.tryAcquire("start")) return
        scope.launch {
            try {
                val detail = client.startWorkoutSession(templateId, forceNew)
                val dash = runCatching { client.workoutDashboard() }.getOrNull()
                _state.update {
                    it.copy(
                        activeWorkoutSession = detail,
                        workoutFinishSummary = null,
                        workoutDashboard = dash ?: it.workoutDashboard,
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao iniciar treino: ${t.message}", isError = true))
                }
            } finally {
                inFlightWorkoutStart.release("start")
            }
        }
    }

    fun resumeActiveWorkout(sessionId: String) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val detail = client.getWorkoutSession(sessionId)
                _state.update { it.copy(activeWorkoutSession = detail, workoutFinishSummary = null) }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao retomar treino: ${t.message}", isError = true))
                }
            }
        }
    }

    fun minimizeActiveWorkout() {
        _state.update { it.copy(activeWorkoutSession = null) }
        refreshWorkouts()
    }

    fun upsertWorkoutSet(
        sessionId: String,
        exerciseId: String,
        setNumber: Int,
        weightKg: Double?,
        reps: Int?,
        note: String = "",
        completed: Boolean = true,
    ) {
        val client = apiClient ?: return
        val req = UpsertSetLogRequest(
            sessionExerciseId = exerciseId,
            setNumber = setNumber,
            weightKg = weightKg,
            reps = reps,
            note = note,
            completed = completed,
        )

        val setKey = "$sessionId:$exerciseId:$setNumber"
        inFlightWorkoutSets.tryAcquire(setKey)
        val wasEditing = _state.value.editingCompletedSession?.session?.id == sessionId
        _state.update { cur ->
            cur.copy(
                activeWorkoutSession = cur.activeWorkoutSession
                    ?.takeIf { it.session.id == sessionId }
                    ?.withOptimisticSet(req)
                    ?: cur.activeWorkoutSession,
                editingCompletedSession = cur.editingCompletedSession
                    ?.takeIf { it.session.id == sessionId }
                    ?.withOptimisticSet(req)
                    ?: cur.editingCompletedSession,
            )
        }

        scope.launch {
            try {
                val resp = client.upsertWorkoutSet(sessionId, req)
                _state.update { cur ->
                    cur.copy(
                        activeWorkoutSession = cur.activeWorkoutSession
                            ?.takeIf { it.session.id == sessionId }
                            ?.withServerSet(resp.setLog, resp.session)
                            ?: cur.activeWorkoutSession,
                        editingCompletedSession = cur.editingCompletedSession
                            ?.takeIf { it.session.id == sessionId }
                            ?.withServerSet(resp.setLog, resp.session)
                            ?: cur.editingCompletedSession,
                    )
                }
                if (wasEditing) {
                    refreshWorkouts()
                }
            } catch (t: Throwable) {
                val serverTruth = runCatching { client.getWorkoutSession(sessionId) }.getOrNull()
                _state.update { cur ->
                    cur.copy(
                        activeWorkoutSession = if (cur.activeWorkoutSession?.session?.id == sessionId && serverTruth != null) {
                            serverTruth
                        } else {
                            cur.activeWorkoutSession
                        },
                        editingCompletedSession = if (cur.editingCompletedSession?.session?.id == sessionId && serverTruth != null) {
                            serverTruth
                        } else {
                            cur.editingCompletedSession
                        },
                        banner = BannerFeedback("Falha ao salvar série: ${t.message}", isError = true),
                    )
                }
            } finally {
                inFlightWorkoutSets.release(setKey)
            }
        }
    }

    fun deleteWorkoutSet(sessionId: String, setId: String) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val updated = client.deleteWorkoutSet(sessionId, setId)
                _state.update { cur ->
                    cur.copy(
                        activeWorkoutSession = if (cur.activeWorkoutSession?.session?.id == sessionId) {
                            updated
                        } else {
                            cur.activeWorkoutSession
                        },
                        editingCompletedSession = if (cur.editingCompletedSession?.session?.id == sessionId) {
                            updated
                        } else {
                            cur.editingCompletedSession
                        },
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao remover série: ${t.message}", isError = true))
                }
            }
        }
    }

    fun applyWorkoutBlockAction(
        sessionId: String,
        blockId: String,
        action: WorkoutBlockAction,
        skipReason: String? = null,
    ) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val updated = client.applyWorkoutBlockAction(sessionId, blockId, action, skipReason)
                _state.update { cur ->
                    val shouldUpdate = cur.activeWorkoutSession?.session?.id == sessionId &&
                        updated.session.status == WorkoutSessionStatus.IN_PROGRESS
                    cur.copy(
                        activeWorkoutSession = if (shouldUpdate) updated else cur.activeWorkoutSession,
                        banner = if (action == WorkoutBlockAction.DEFER) {
                            BannerFeedback("Bloco movido para o final do treino.")
                        } else {
                            cur.banner
                        },
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Ação no bloco não concluída: ${t.message}", isError = true))
                }
            }
        }
    }

    fun finishWorkoutSession(sessionId: String, abandon: Boolean = false, notes: String = "") {
        val client = apiClient ?: return
        scope.launch {
            try {
                val summary = client.finishWorkoutSession(sessionId, abandon, notes)
                val ov = runCatching { client.overview() }.getOrNull()
                val dash = runCatching { client.workoutDashboard() }.getOrNull()
                _state.update { cur ->
                    cur.copy(
                        activeWorkoutSession = null,
                        workoutFinishSummary = if (abandon) null else summary,
                        overview = ov ?: cur.overview,
                        workoutDashboard = dash ?: cur.workoutDashboard,
                        banner = if (abandon) BannerFeedback("Treino descartado.") else cur.banner,
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao encerrar treino: ${t.message}", isError = true))
                }
            }
        }
    }

    fun dismissWorkoutFinishSummary() {
        _state.update { it.copy(workoutFinishSummary = null) }
    }

    fun loadExerciseHistory(canonicalKey: String) {
        val client = apiClient ?: return
        scope.launch {
            _state.update { it.copy(isLoadingExerciseHistory = true) }
            try {
                val hist = client.exerciseHistory(canonicalKey)
                _state.update {
                    it.copy(isLoadingExerciseHistory = false, selectedExerciseHistory = hist)
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isLoadingExerciseHistory = false,
                        banner = BannerFeedback("Erro ao carregar histórico: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun clearSelectedExerciseHistory() {
        _state.update { it.copy(selectedExerciseHistory = null) }
    }

    fun openCompletedSessionForEdit(sessionId: String) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val detail = client.getWorkoutSession(sessionId)
                _state.update { it.copy(editingCompletedSession = detail) }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao abrir sessão: ${t.message}", isError = true))
                }
            }
        }
    }

    fun closeEditingCompletedSession() {
        _state.update { it.copy(editingCompletedSession = null) }
        refreshWorkouts()
    }

    fun deleteWorkoutSession(sessionId: String) {
        val client = apiClient ?: return
        scope.launch {
            try {
                client.deleteWorkoutSession(sessionId)
                val ov = runCatching { client.overview() }.getOrNull()
                val dash = runCatching { client.workoutDashboard() }.getOrNull()
                _state.update { cur ->
                    cur.copy(
                        editingCompletedSession = if (cur.editingCompletedSession?.session?.id == sessionId) {
                            null
                        } else {
                            cur.editingCompletedSession
                        },
                        activeWorkoutSession = if (cur.activeWorkoutSession?.session?.id == sessionId) {
                            null
                        } else {
                            cur.activeWorkoutSession
                        },
                        overview = ov ?: cur.overview,
                        workoutDashboard = dash ?: cur.workoutDashboard,
                        banner = BannerFeedback("Treino excluído e recordes recalculados."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao excluir treino: ${t.message}", isError = true))
                }
            }
        }
    }

    private fun requireMediaClient(): RoutineApiClient? {
        val client = apiClient
        if (client == null) {
            _state.update {
                it.copy(
                    banner = BannerFeedback(
                        message = "Configure o servidor em Ajustes para gerenciar sua lista.",
                        isError = true,
                    ),
                )
            }
        }
        return client
    }

    fun createMediaItem(
        kind: MediaKind,
        title: String,
        reason: String,
        url: String?,
        tags: List<String>,
    ) {
        val client = requireMediaClient() ?: return
        val cleanTitle = title.trim()
        val cleanReason = reason.trim()
        if (cleanTitle.isEmpty() || cleanReason.isEmpty()) return
        val guardKey = "create"
        if (!inFlightMedia.tryAcquire(guardKey)) return

        scope.launch {
            try {
                client.createMediaItem(
                    CreateMediaItemRequest(
                        kind = kind,
                        title = cleanTitle,
                        reason = cleanReason,
                        url = url?.trim()?.takeIf { it.isNotEmpty() },
                        tags = tags,
                    ),
                )
                val refreshed = runCatching { client.listMediaItems(status = "all") }.getOrNull()
                _state.update { cur ->
                    cur.copy(
                        mediaItems = refreshed?.items ?: cur.mediaItems,
                        mediaCounts = refreshed?.counts ?: cur.mediaCounts,
                        banner = BannerFeedback("Salvo em Listas (${kind.labelPt})."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao salvar item: ${t.message}", isError = true))
                }
            } finally {
                inFlightMedia.release(guardKey)
            }
        }
    }

    fun updateMediaItem(
        id: String,
        kind: MediaKind,
        title: String,
        reason: String,
        url: String?,
        tags: List<String>,
        status: MediaStatus,
    ) {
        val client = requireMediaClient() ?: return
        val cleanTitle = title.trim()
        val cleanReason = reason.trim()
        if (cleanTitle.isEmpty() || cleanReason.isEmpty()) return
        if (!inFlightMedia.tryAcquire(id)) return

        scope.launch {
            try {
                client.updateMediaItem(
                    id = id,
                    req = UpdateMediaItemRequest(
                        kind = kind,
                        title = cleanTitle,
                        reason = cleanReason,
                        url = url?.trim() ?: "",
                        tags = tags,
                        status = status,
                    ),
                )
                val refreshed = runCatching { client.listMediaItems(status = "all") }.getOrNull()
                _state.update { cur ->
                    cur.copy(
                        mediaItems = refreshed?.items ?: cur.mediaItems,
                        mediaCounts = refreshed?.counts ?: cur.mediaCounts,
                        banner = BannerFeedback("Item atualizado."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao atualizar item: ${t.message}", isError = true))
                }
            } finally {
                inFlightMedia.release(id)
            }
        }
    }

    fun setMediaItemStatus(id: String, status: MediaStatus) {
        val client = requireMediaClient() ?: return
        if (!inFlightMedia.tryAcquire(id)) return

        scope.launch {
            try {
                client.updateMediaItem(
                    id = id,
                    req = UpdateMediaItemRequest(status = status),
                )
                val refreshed = runCatching { client.listMediaItems(status = "all") }.getOrNull()
                val feedback = when (status) {
                    MediaStatus.IN_PROGRESS -> "Marcado como em andamento."
                    MediaStatus.DONE -> "Marcado como concluído."
                    MediaStatus.QUEUED -> "Movido de volta para a fila."
                }
                _state.update { cur ->
                    cur.copy(
                        mediaItems = refreshed?.items ?: cur.mediaItems,
                        mediaCounts = refreshed?.counts ?: cur.mediaCounts,
                        banner = BannerFeedback(feedback),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao atualizar status: ${t.message}", isError = true))
                }
            } finally {
                inFlightMedia.release(id)
            }
        }
    }

    fun deleteMediaItem(id: String) {
        val client = requireMediaClient() ?: return
        if (!inFlightMedia.tryAcquire(id)) return

        scope.launch {
            try {
                client.deleteMediaItem(id)
                val refreshed = runCatching { client.listMediaItems(status = "all") }.getOrNull()
                _state.update { cur ->
                    cur.copy(
                        mediaItems = refreshed?.items ?: cur.mediaItems.filterNot { it.id == id },
                        mediaCounts = refreshed?.counts ?: cur.mediaCounts,
                        banner = BannerFeedback("Item excluído da lista."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(banner = BannerFeedback("Erro ao excluir item: ${t.message}", isError = true))
                }
            } finally {
                inFlightMedia.release(id)
            }
        }
    }

    fun logWater(amountMl: Int, note: String? = null) {
        if (amountMl <= 0) return
        val client = apiClient ?: run {
            showError("Conecte ao servidor em Ajustes para registrar água.")
            return
        }
        val previous = _state.value.hydration
        if (previous != null) {
            val newTotal = previous.todayTotalMl + amountMl
            val goal = previous.settings.dailyGoalMl.coerceAtLeast(1)
            val newRemaining = (goal - newTotal).coerceAtLeast(0)
            val newProgress = newTotal.toFloat() / goal.toFloat()
            val newlyReached = newTotal >= goal
            _state.update { cur ->
                cur.copy(
                    hydration = previous.copy(
                        todayTotalMl = newTotal,
                        remainingMl = newRemaining,
                        progressFraction = newProgress,
                        goalReached = newlyReached,
                    ),
                )
            }
        }
        scope.launch {
            try {
                val updated = client.logWater(LogWaterRequest(amountMl = amountMl, note = note))
                _state.update { it.copy(hydration = updated) }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        hydration = previous ?: it.hydration,
                        banner = BannerFeedback("Erro ao registrar água: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun deleteWaterLog(entryId: String) {
        val client = apiClient ?: return
        val previous = _state.value.hydration
        scope.launch {
            try {
                val updated = client.deleteWaterLog(entryId)
                _state.update { it.copy(hydration = updated) }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        hydration = previous ?: it.hydration,
                        banner = BannerFeedback("Erro ao remover registro: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun updateHydrationSettings(req: UpdateHydrationSettingsRequest) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val updated = client.updateHydrationSettings(req)
                _state.update {
                    it.copy(
                        hydration = updated,
                        banner = BannerFeedback("Preferências de hidratação atualizadas."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        banner = BannerFeedback("Erro ao salvar hidratação: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun setAutoRescheduleEnabled(enabled: Boolean) {
        val prevConfig = _state.value.config
        val prevSettings = _state.value.appSettings
        val optimisticSettings = (prevSettings ?: AppSettings(
            autoRescheduleEnabled = prevConfig.autoRescheduleEnabled,
            modules = prevConfig.modules,
        )).copy(autoRescheduleEnabled = enabled)
        val client = apiClient
        val nextConfig = prevConfig.copy(
            autoRescheduleEnabled = enabled,
            pendingSettingsSync = client == null || prevConfig.pendingSettingsSync,
        )
        storage.save(nextConfig)
        _state.update { it.copy(config = nextConfig, appSettings = optimisticSettings) }

        if (client == null) return
        scope.launch {
            try {
                val updated = client.updateAppSettings(
                    UpdateAppSettingsRequest(autoRescheduleEnabled = enabled),
                )
                val confirmedCfg = _state.value.config.copy(
                    autoRescheduleEnabled = updated.autoRescheduleEnabled,
                    modules = updated.modules,
                    pendingSettingsSync = false,
                )
                storage.save(confirmedCfg)
                _state.update {
                    it.copy(
                        config = confirmedCfg,
                        appSettings = updated,
                        banner = BannerFeedback(
                            if (enabled) {
                                "Reorganização automática ativada."
                            } else {
                                "Reorganização automática desativada."
                            },
                        ),
                    )
                }
            } catch (t: Throwable) {
                storage.save(prevConfig)
                _state.update {
                    it.copy(
                        config = prevConfig,
                        appSettings = prevSettings,
                        banner = BannerFeedback("Erro ao salvar preferência: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun setModuleEnabled(module: AppModule, enabled: Boolean) {
        val prevConfig = _state.value.config
        val prevSettings = _state.value.appSettings
        val currentModules = _state.value.effectiveModules
        val nextModules = currentModules.withModule(module, enabled)
        val optimisticSettings = (prevSettings ?: AppSettings(
            autoRescheduleEnabled = prevConfig.autoRescheduleEnabled,
            modules = currentModules,
        )).copy(modules = nextModules)
        val client = apiClient
        val nextConfig = prevConfig.copy(
            modules = nextModules,
            pendingSettingsSync = client == null || prevConfig.pendingSettingsSync,
        )
        storage.save(nextConfig)
        _state.update { it.copy(config = nextConfig, appSettings = optimisticSettings) }

        if (enabled) {
            when (module) {
                AppModule.HYDRATION -> refreshHydration()
                AppModule.WORKOUTS -> refreshWorkouts()
                AppModule.LISTS -> refreshMediaItems()
                else -> Unit
            }
        }

        if (client == null) return
        scope.launch {
            try {
                val updated = client.updateAppSettings(
                    UpdateAppSettingsRequest(modules = UpdateFeatureModules.single(module, enabled)),
                )
                val confirmedCfg = _state.value.config.copy(
                    autoRescheduleEnabled = updated.autoRescheduleEnabled,
                    modules = updated.modules,
                    pendingSettingsSync = false,
                )
                storage.save(confirmedCfg)
                _state.update {
                    it.copy(
                        config = confirmedCfg,
                        appSettings = updated,
                        banner = BannerFeedback(
                            if (enabled) "${module.titlePt} ativada." else "${module.titlePt} desativada.",
                        ),
                    )
                }
            } catch (t: Throwable) {
                storage.save(prevConfig)
                _state.update {
                    it.copy(
                        config = prevConfig,
                        appSettings = prevSettings,
                        banner = BannerFeedback("Erro ao atualizar função: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    suspend fun probeOnboardingConnection(
        serverUrl: String,
        authToken: String,
    ): OnboardingProbeResult {
        val cleanUrl = serverUrl.trim().trimEnd('/')
        val cleanToken = authToken.trim()
        if (cleanUrl.isBlank() || cleanToken.isBlank()) {
            return OnboardingProbeResult(
                success = false,
                errorMessage = "Informe a URL do servidor e o Bearer Token.",
            )
        }
        val probeClient = RoutineApiClient(cleanUrl, cleanToken)
        return try {
            val health = probeClient.health()
            val settings = probeClient.appSettings()
            OnboardingProbeResult(
                success = true,
                llmProvider = health.llmProvider,
                settings = settings,
            )
        } catch (t: Throwable) {
            OnboardingProbeResult(
                success = false,
                errorMessage = t.message ?: "Não foi possível conectar ao servidor.",
            )
        } finally {
            probeClient.close()
        }
    }

    fun completeOnboarding(
        serverUrl: String,
        authToken: String,
        darkTheme: Boolean,
        hideSleepInWeek: Boolean,
        autoRescheduleEnabled: Boolean,
        modules: FeatureModules,
    ) {
        val cleanUrl = serverUrl.trim().trimEnd('/')
        val cleanToken = authToken.trim()
        val configured = cleanUrl.isNotBlank() && cleanToken.isNotBlank()
        val nextConfig = RoutineAppConfig(
            serverUrl = cleanUrl.ifBlank { _state.value.config.serverUrl },
            authToken = cleanToken,
            darkTheme = darkTheme,
            hideSleepInWeek = hideSleepInWeek,
            onboardingCompleted = true,
            autoRescheduleEnabled = autoRescheduleEnabled,
            modules = modules,
            // Mark pending so reconnect/refreshAll pushes these choices on connect
            pendingSettingsSync = true,
        )
        storage.save(nextConfig)
        _state.update {
            it.copy(
                config = nextConfig,
                appSettings = AppSettings(
                    autoRescheduleEnabled = autoRescheduleEnabled,
                    modules = modules,
                ),
            )
        }
        if (configured) {
            reconnect(nextConfig)
        } else {
            disconnect()
            _state.update { it.copy(connectionStatus = ConnectionStatus.UNCONFIGURED) }
        }
    }

    fun refreshMediaItems() {
        val client = apiClient ?: return
        scope.launch {
            runCatching { client.listMediaItems(status = "all") }
                .onSuccess { resp ->
                    _state.update { it.copy(mediaItems = resp.items, mediaCounts = resp.counts) }
                }
        }
    }

    fun refreshHydration(showLoading: Boolean = false) {
        val client = apiClient ?: return
        scope.launch {
            if (showLoading) {
                _state.update { it.copy(isLoading = true) }
            }
            try {
                val status = client.hydrationStatus()
                _state.update {
                    it.copy(
                        hydration = status,
                        isLoading = if (showLoading) false else it.isLoading,
                    )
                }
            } catch (_: Throwable) {
                if (showLoading) {
                    _state.update { it.copy(isLoading = false) }
                }
            }
        }
    }

    fun close() {
        disconnect()
    }

    private fun reconnect(cfg: RoutineAppConfig) {
        disconnect()
        val client = RoutineApiClient(cfg.serverUrl, cfg.authToken)
        apiClient = client
        _state.update { it.copy(connectionStatus = ConnectionStatus.CONNECTING) }
        refreshAll()
        sseJob = scope.launch {
            client.observeSseEvents().collect { msg ->
                when (msg) {
                    SseStreamMessage.Connected -> {
                        _state.update { it.copy(connectionStatus = ConnectionStatus.ONLINE) }
                    }

                    is SseStreamMessage.Disconnected -> {
                        _state.update { it.copy(connectionStatus = ConnectionStatus.OFFLINE) }
                    }

                    is SseStreamMessage.Event -> handleSseEvent(msg.event)
                }
            }
        }
    }

    private fun handleSseEvent(event: SseEvent) {
        when (event) {
            is SseEvent.ScheduleUpdated -> {
                _state.update {
                    it.copy(
                        banner = BannerFeedback(
                            message = event.summaryPt.ifBlank { "Agenda sincronizada." },
                            showUndo = event.changesetId != null,
                        ),
                    )
                }
                refreshAll()
            }

            is SseEvent.ProposalCreated -> {
                _state.update {
                    it.copy(banner = BannerFeedback("Nova proposta do agente: ${event.proposal.summaryPt}"))
                }
                refreshAll()
            }

            is SseEvent.ProposalResolved -> refreshAll()

            is SseEvent.Reminder -> {
                _state.update {
                    it.copy(banner = BannerFeedback("Em ${event.startsInMinutes} min: ${event.title}"))
                }
            }

            is SseEvent.HydrationUpdated -> {
                refreshHydration()
            }

            is SseEvent.SettingsUpdated -> {
                if (!shouldApplyIncomingServerSettings(_state.value.config.pendingSettingsSync)) {
                    return
                }
                val updated = event.settings
                val syncedCfg = _state.value.config.copy(
                    autoRescheduleEnabled = updated.autoRescheduleEnabled,
                    modules = updated.modules,
                    pendingSettingsSync = false,
                )
                storage.save(syncedCfg)
                _state.update {
                    it.copy(
                        config = syncedCfg,
                        appSettings = updated,
                    )
                }
            }

            is SseEvent.GoogleCalendarUpdated -> {
                refreshGoogleCalendarStatus()
                if (event.lastSyncError != null) {
                    _state.update {
                        it.copy(
                            banner = BannerFeedback(
                                message = "Google Agenda: ${event.lastSyncError}",
                                isError = true,
                            ),
                        )
                    }
                }
            }
        }
    }

    // ── Google Calendar Integration & Fixed Block Actions ─────────────────

    fun refreshGoogleCalendarStatus(serverUrlOverride: String? = null, authTokenOverride: String? = null) {
        scope.launch {
            val client = if (serverUrlOverride != null && authTokenOverride != null) {
                val cleanUrl = serverUrlOverride.trim().trimEnd('/')
                val cleanTok = authTokenOverride.trim()
                if (cleanUrl.isBlank() || cleanTok.isBlank()) return@launch
                RoutineApiClient(cleanUrl, cleanTok)
            } else {
                apiClient ?: return@launch
            }
            val tempClient = serverUrlOverride != null && authTokenOverride != null
            try {
                val status = client.googleCalendarStatus()
                _state.update { it.copy(googleCalendarStatus = status) }
            } catch (_: Throwable) {
                // Non-fatal: older servers or offline state
            } finally {
                if (tempClient) client.close()
            }
        }
    }

    fun requestGoogleAuthUrl(
        serverUrlOverride: String? = null,
        authTokenOverride: String? = null,
        onUrlReady: (String) -> Unit,
    ) {
        scope.launch {
            val tempClient = serverUrlOverride != null && authTokenOverride != null
            val client = if (tempClient) {
                RoutineApiClient(
                    serverUrlOverride.trim().trimEnd('/'),
                    authTokenOverride.trim(),
                )
            } else {
                apiClient ?: run {
                    showError("Conecte o servidor primeiro para vincular o Google Agenda.")
                    return@launch
                }
            }
            try {
                val resp = client.createGoogleAuthUrl()
                onUrlReady(resp.authUrl)
            } catch (t: Throwable) {
                showError("Não foi possível iniciar login no Google: ${t.message}")
            } finally {
                if (tempClient) client.close()
            }
        }
    }

    fun exchangeGoogleAuthCode(
        code: String,
        serverUrlOverride: String? = null,
        authTokenOverride: String? = null,
    ) {
        scope.launch {
            val tempClient = serverUrlOverride != null && authTokenOverride != null
            val client = if (tempClient) {
                RoutineApiClient(
                    serverUrlOverride.trim().trimEnd('/'),
                    authTokenOverride.trim(),
                )
            } else {
                apiClient ?: run {
                    showError("Conecte o servidor primeiro para vincular o Google Agenda.")
                    return@launch
                }
            }
            _state.update { it.copy(isSyncingGoogleCalendar = true) }
            try {
                val connected = client.exchangeGoogleAuthCode(code)
                _state.update {
                    it.copy(
                        googleCalendarStatus = connected,
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback(
                            "Google Agenda conectado (${connected.accountEmail ?: "OK"})!",
                        ),
                    )
                }
                if (!tempClient && _state.value.config.isConfigured) {
                    refreshAll()
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback(
                            "Falha ao conectar Google Agenda: ${t.message}",
                            isError = true,
                        ),
                    )
                }
            } finally {
                if (tempClient) client.close()
            }
        }
    }

    fun resolveGoogleOAuthClientId(
        serverUrlOverride: String? = null,
        authTokenOverride: String? = null,
        onResolved: (String?) -> Unit,
    ) {
        val cached = _state.value.googleCalendarStatus?.oauthClientId?.takeIf { it.isNotBlank() }
        if (cached != null && serverUrlOverride == null) {
            onResolved(cached)
            return
        }
        scope.launch {
            val tempClient = serverUrlOverride != null && authTokenOverride != null
            val client = if (tempClient) {
                RoutineApiClient(
                    serverUrlOverride.trim().trimEnd('/'),
                    authTokenOverride.trim(),
                )
            } else {
                apiClient ?: run {
                    showError("Conecte o servidor primeiro para vincular o Google Agenda.")
                    onResolved(null)
                    return@launch
                }
            }
            try {
                val status = client.googleCalendarStatus()
                _state.update { it.copy(googleCalendarStatus = status) }
                onResolved(status.oauthClientId?.takeIf { it.isNotBlank() })
            } catch (t: Throwable) {
                showError("Não foi possível consultar Google Agenda no servidor: ${t.message}")
                onResolved(null)
            } finally {
                if (tempClient) client.close()
            }
        }
    }

    fun updateGoogleCalendarSettings(
        req: UpdateGoogleCalendarSettingsRequest,
        syncAfter: Boolean = false,
        serverUrlOverride: String? = null,
        authTokenOverride: String? = null,
    ) {
        scope.launch {
            val tempClient = serverUrlOverride != null && authTokenOverride != null
            val client = if (tempClient) {
                RoutineApiClient(
                    serverUrlOverride.trim().trimEnd('/'),
                    authTokenOverride.trim(),
                )
            } else {
                apiClient ?: return@launch
            }
            _state.update { it.copy(isSyncingGoogleCalendar = syncAfter) }
            try {
                val updated = client.updateGoogleCalendarSettings(req)
                _state.update { it.copy(googleCalendarStatus = updated) }
                if (syncAfter) {
                    val syncResp = client.syncGoogleCalendarNow()
                    val ov = runCatching { client.overview() }.getOrNull()
                    _state.update { current ->
                        current.copy(
                            googleCalendarStatus = syncResp.status,
                            overview = ov ?: current.overview,
                            isSyncingGoogleCalendar = false,
                            banner = BannerFeedback(
                                "Google Agenda sincronizado (+${syncResp.summary.pulledUpserted} puxados, +${syncResp.summary.pushedCreated} enviados).",
                            ),
                        )
                    }
                } else {
                    val ov = runCatching { client.overview() }.getOrNull()
                    _state.update { current ->
                        current.copy(
                            overview = ov ?: current.overview,
                            isSyncingGoogleCalendar = false,
                        )
                    }
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback("Erro ao atualizar Google Agenda: ${t.message}", isError = true),
                    )
                }
            } finally {
                if (tempClient) client.close()
            }
        }
    }

    fun refreshGoogleCalendars() {
        val client = apiClient ?: return
        scope.launch {
            _state.update { it.copy(isSyncingGoogleCalendar = true) }
            try {
                val updated = client.refreshGoogleCalendars()
                _state.update {
                    it.copy(
                        googleCalendarStatus = updated,
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback("Lista de calendários do Google atualizada."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback("Falha ao atualizar calendários: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun syncGoogleCalendarNow() {
        val client = apiClient ?: return
        scope.launch {
            _state.update { it.copy(isSyncingGoogleCalendar = true) }
            try {
                val resp = client.syncGoogleCalendarNow()
                val ov = runCatching { client.overview() }.getOrNull()
                _state.update { current ->
                    current.copy(
                        googleCalendarStatus = resp.status,
                        overview = ov ?: current.overview,
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback(
                            "Google Agenda sincronizado (${resp.summary.pulledUpserted} puxados, ${resp.summary.pushedCreated + resp.summary.pushedUpdated} enviados).",
                        ),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback("Erro na sincronização com o Google: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun disconnectGoogleCalendar(deletePushedEvents: Boolean, removePulledBlocks: Boolean) {
        val client = apiClient ?: return
        scope.launch {
            _state.update { it.copy(isSyncingGoogleCalendar = true) }
            try {
                val status = client.disconnectGoogleCalendar(
                    DisconnectGoogleCalendarRequest(
                        deletePushedEvents = deletePushedEvents,
                        removePulledBlocks = removePulledBlocks,
                    ),
                )
                val ov = runCatching { client.overview() }.getOrNull()
                _state.update { current ->
                    current.copy(
                        googleCalendarStatus = status,
                        overview = ov ?: current.overview,
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback("Google Agenda desconectado."),
                    )
                }
            } catch (t: Throwable) {
                _state.update {
                    it.copy(
                        isSyncingGoogleCalendar = false,
                        banner = BannerFeedback("Erro ao desconectar Google Agenda: ${t.message}", isError = true),
                    )
                }
            }
        }
    }

    fun updateFixedBlock(
        blockId: String,
        title: String,
        dateLocal: String,
        startHhmm: String,
        endHhmm: String,
    ) {
        val client = apiClient ?: return
        scope.launch {
            try {
                val resp = client.updateTimeBlock(
                    blockId = blockId,
                    req = UpdateTimeBlockRequest(
                        title = title.trim(),
                        dateLocal = dateLocal.trim(),
                        startHhmm = startHhmm.trim(),
                        endHhmm = endHhmm.trim(),
                    ),
                )
                val ov = runCatching { client.overview() }.getOrNull()
                _state.update { current ->
                    current.copy(
                        overview = ov ?: current.overview,
                        banner = BannerFeedback(
                            message = resp.summaryPt.ifBlank { "Compromisso atualizado." },
                            showUndo = resp.changesetId != null,
                        ),
                    )
                }
            } catch (t: Throwable) {
                showError("Não foi possível atualizar o compromisso: ${t.message}")
            }
        }
    }

    fun deleteFixedBlock(blockId: String) {
        val client = apiClient ?: return
        scope.launch {
            try {
                client.deleteTimeBlock(blockId)
                val ov = runCatching { client.overview() }.getOrNull()
                val gcal = runCatching { client.googleCalendarStatus() }.getOrNull()
                _state.update { current ->
                    current.copy(
                        overview = ov ?: current.overview,
                        googleCalendarStatus = gcal ?: current.googleCalendarStatus,
                        banner = BannerFeedback("Compromisso removido."),
                    )
                }
            } catch (t: Throwable) {
                showError("Não foi possível remover o compromisso: ${t.message}")
            }
        }
    }

    private fun disconnect() {
        sseJob?.cancel()
        sseJob = null
        apiClient?.close()
        apiClient = null
    }
}

private fun WorkoutSessionDetail.withOptimisticSet(req: UpsertSetLogRequest): WorkoutSessionDetail =
    copy(
        blocks = blocks.map { bd ->
            bd.copy(
                exercises = bd.exercises.map { ed ->
                    if (ed.exercise.id != req.sessionExerciseId) {
                        ed
                    } else {
                        val existing = ed.sets.firstOrNull { it.setNumber == req.setNumber }
                        val updatedLog = (existing ?: WorkoutSetLog(
                            id = "optimistic-${req.sessionExerciseId}-${req.setNumber}",
                            sessionId = session.id,
                            sessionBlockId = bd.block.id,
                            sessionExerciseId = req.sessionExerciseId,
                            exerciseCanonicalKey = ed.exercise.canonicalKey,
                            exerciseDisplayName = ed.exercise.displayName,
                            setNumber = req.setNumber,
                        )).copy(
                            weightKg = req.weightKg,
                            reps = req.reps,
                            note = req.note,
                            completed = req.completed,
                        )
                        val nextSets = (ed.sets.filterNot { it.setNumber == req.setNumber } + updatedLog)
                            .sortedBy { it.setNumber }
                        ed.copy(sets = nextSets)
                    }
                },
            )
        },
    )

private fun WorkoutSessionDetail.withServerSet(
    setLog: WorkoutSetLog,
    updatedSession: com.pedro.routine.model.WorkoutSession,
): WorkoutSessionDetail =
    copy(
        session = updatedSession,
        blocks = blocks.map { bd ->
            bd.copy(
                exercises = bd.exercises.map { ed ->
                    if (ed.exercise.id != setLog.sessionExerciseId) {
                        ed
                    } else {
                        val nextSets = (ed.sets.filterNot { it.setNumber == setLog.setNumber } + setLog)
                            .sortedBy { it.setNumber }
                        ed.copy(sets = nextSets)
                    }
                },
            )
        },
    )
