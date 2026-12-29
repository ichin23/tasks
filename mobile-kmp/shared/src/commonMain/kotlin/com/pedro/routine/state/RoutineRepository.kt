package com.pedro.routine.state

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.ChatMessageDto
import com.pedro.routine.model.CreateProjectRequest
import com.pedro.routine.model.CreateTaskRequest
import com.pedro.routine.model.ParsedTimetable
import com.pedro.routine.model.PendingProposal
import com.pedro.routine.model.Priority
import com.pedro.routine.model.ProposalPayload
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.SseEvent
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.TimeWindow
import com.pedro.routine.model.UpsertHabitRequest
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
)

class InFlightGuard {
    private val activeKeys = mutableSetOf<String>()

    fun tryAcquire(key: String): Boolean = activeKeys.add(key)

    fun release(key: String) {
        activeKeys.remove(key)
    }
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

    init {
        val cfg = _state.value.config
        if (cfg.isConfigured) {
            reconnect(cfg)
        }
    }

    fun updateConfig(newConfig: RoutineAppConfig, testAfterSave: Boolean = true) {
        val cleaned = newConfig.copy(
            serverUrl = newConfig.serverUrl.trim().trimEnd('/'),
            authToken = newConfig.authToken.trim(),
        )
        storage.save(cleaned)
        _state.update { it.copy(config = cleaned) }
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
                val ov = client.overview()
                val history = runCatching { client.chatHistory(80) }.getOrElse { _state.value.chatMessages }
                val pdfProposal = ov.pendingProposals.firstOrNull { it.payload is ProposalPayload.PdfImport }
                _state.update { current ->
                    current.copy(
                        isLoading = false,
                        connectionStatus = ConnectionStatus.ONLINE,
                        llmProvider = health.llmProvider,
                        overview = ov,
                        chatMessages = history,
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
                    client.reportTaskProgress(
                        taskId = taskId,
                        addActualMinutes = logged,
                        markDone = markDone,
                    )
                    val ov = client.overview()
                    _state.update {
                        it.copy(
                            overview = ov,
                            banner = BannerFeedback(
                                message = if (markDone) {
                                    "Tarefa concluída e agenda ajustada."
                                } else {
                                    "Sessão concluída (+${logged}min registrados)."
                                },
                                showUndo = true,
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
                client.reportTaskProgress(
                    taskId = taskId,
                    addActualMinutes = logged,
                    markDone = false,
                )
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback("+${logged}min salvos na tarefa.", showUndo = true),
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
                client.reportTaskProgress(taskId = taskId, markDone = true)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback("Tarefa concluída e agenda ajustada.", showUndo = true),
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
                client.reportTaskProgress(taskId = taskId, delayExtraMinutes = extraMinutes)
                val ov = client.overview()
                _state.update {
                    it.copy(
                        overview = ov,
                        banner = BannerFeedback("+${extraMinutes}min adicionados e semana replanejada.", showUndo = true),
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
                client.reschedule(14)
                val ov = client.overview()
                _state.update {
                    it.copy(overview = ov, banner = BannerFeedback("Tarefa \"$trimmed\" encaixada na agenda.", showUndo = true))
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
                client.reschedule(14)
                val ov = client.overview()
                _state.update {
                    it.copy(overview = ov, banner = BannerFeedback("Hábito \"$trimmed\" salvo e agendado.", showUndo = true))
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
        }
    }

    private fun disconnect() {
        sseJob?.cancel()
        sseJob = null
        apiClient?.close()
        apiClient = null
    }
}
