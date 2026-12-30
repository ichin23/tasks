package com.pedro.routine.android.widget

import android.content.Context
import com.pedro.routine.android.AndroidConfigStorage
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.Task
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.removeTaskOptimistically
import com.pedro.routine.network.RoutineApiClient
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

interface WidgetTaskApi {
    suspend fun fetchOverview(): ScheduleOverview
    suspend fun completeTask(taskId: String)
    fun close()
}

private class RoutineWidgetTaskApi(
    private val client: RoutineApiClient,
) : WidgetTaskApi {
    override suspend fun fetchOverview(): ScheduleOverview = withTimeout(WIDGET_NETWORK_TIMEOUT_MS) {
        client.overview()
    }

    override suspend fun completeTask(taskId: String) = withTimeout(WIDGET_NETWORK_TIMEOUT_MS) {
        client.reportTaskProgress(taskId = taskId, markDone = true)
    }

    override fun close() {
        client.close()
    }

    companion object {
        private const val WIDGET_NETWORK_TIMEOUT_MS = 10_000L
    }
}

class WidgetTaskCoordinator(
    private val cacheStore: WidgetCacheStore,
    private val apiFactory: () -> WidgetTaskApi?,
    private val onRender: suspend () -> Unit,
    private val clockMs: () -> Long = { System.currentTimeMillis() },
) {
    private val guardMutex = Mutex()
    private val inFlightTaskIds = mutableSetOf<String>()

    suspend fun refresh() {
        val api = apiFactory() ?: run {
            onRender()
            return
        }
        try {
            val fresh = api.fetchOverview()
            guardMutex.withLock {
                val existing = cacheStore.load()
                cacheStore.save(
                    existing.copy(
                        overview = fresh,
                        lastSyncedEpochMs = clockMs(),
                        isOffline = false,
                        lastError = null,
                    ),
                )
            }
        } catch (_: TimeoutCancellationException) {
            markRefreshOffline()
        } catch (ce: CancellationException) {
            throw ce
        } catch (_: Throwable) {
            markRefreshOffline()
        } finally {
            api.close()
        }
        onRender()
    }

    private suspend fun markRefreshOffline() {
        guardMutex.withLock {
            val existing = cacheStore.load()
            cacheStore.save(
                existing.copy(
                    isOffline = true,
                    lastError = null,
                ),
            )
        }
    }

    suspend fun completeTask(taskId: String) {
        if (taskId.isBlank()) return

        // Deduplicate BEFORE constructing any HTTP client or mutating cache
        val originalTaskAndBlocks = guardMutex.withLock {
            if (!inFlightTaskIds.add(taskId)) {
                return
            }
            val current = cacheStore.load()
            val prevOverview = current.overview
            val origTask = prevOverview?.tasks?.firstOrNull { it.id == taskId }
            val origBlocks = prevOverview?.blocks?.filter { it.kind == BlockKind.TASK && it.refId == taskId }.orEmpty()
            if (prevOverview != null) {
                cacheStore.save(
                    current.copy(
                        overview = removeTaskOptimistically(prevOverview, taskId),
                        lastError = null,
                    ),
                )
            }
            Triple(prevOverview, origTask, origBlocks)
        }

        var api: WidgetTaskApi? = null
        var serverSucceeded = false
        try {
            api = apiFactory()
            if (api == null) {
                restoreFailedComplete(taskId, originalTaskAndBlocks, errorMessage = null)
                onRender()
                return
            }

            // Immediate optimistic render (inside try so any IPC failure still restores & releases guard)
            onRender()

            api.completeTask(taskId)
            serverSucceeded = true

            // Task succeeded on server; refresh overview if reachable without rolling back on follow-up failure
            val refreshed = try {
                api.fetchOverview()
            } catch (_: TimeoutCancellationException) {
                null
            } catch (ce: CancellationException) {
                throw ce
            } catch (_: Throwable) {
                null
            }

            guardMutex.withLock {
                val latest = cacheStore.load()
                if (refreshed != null) {
                    cacheStore.save(
                        latest.copy(
                            overview = refreshed,
                            lastSyncedEpochMs = clockMs(),
                            isOffline = false,
                            lastError = null,
                        ),
                    )
                } else {
                    cacheStore.save(
                        latest.copy(
                            isOffline = true,
                            lastError = null,
                        ),
                    )
                }
            }
        } catch (_: TimeoutCancellationException) {
            if (!serverSucceeded) {
                restoreFailedComplete(taskId, originalTaskAndBlocks, errorMessage = ERROR_COMPLETE_FAILED)
            }
        } catch (ce: CancellationException) {
            if (!serverSucceeded) {
                withContext(NonCancellable) {
                    restoreFailedComplete(taskId, originalTaskAndBlocks, errorMessage = null)
                }
            }
            throw ce
        } catch (_: Throwable) {
            if (!serverSucceeded) {
                restoreFailedComplete(taskId, originalTaskAndBlocks, errorMessage = ERROR_COMPLETE_FAILED)
            }
        } finally {
            withContext(NonCancellable) {
                guardMutex.withLock {
                    inFlightTaskIds.remove(taskId)
                }
                api?.close()
            }
        }

        onRender()
    }

    private suspend fun restoreFailedComplete(
        taskId: String,
        originalTaskAndBlocks: Triple<ScheduleOverview?, Task?, List<TimeBlock>>,
        errorMessage: String?,
    ) {
        guardMutex.withLock {
            val latest = cacheStore.load()
            val restoredOverview = restoreTaskIntoOverview(
                currentOverview = latest.overview,
                fallbackOverview = originalTaskAndBlocks.first,
                taskId = taskId,
                originalTask = originalTaskAndBlocks.second,
                originalBlocks = originalTaskAndBlocks.third,
            )
            cacheStore.save(
                latest.copy(
                    overview = restoredOverview,
                    lastError = errorMessage,
                ),
            )
        }
    }

    private fun restoreTaskIntoOverview(
        currentOverview: ScheduleOverview?,
        fallbackOverview: ScheduleOverview?,
        taskId: String,
        originalTask: Task?,
        originalBlocks: List<TimeBlock>,
    ): ScheduleOverview? {
        val base = currentOverview ?: return fallbackOverview
        if (originalTask == null) return base
        val restoredTasks = base.tasks.map { if (it.id == taskId) originalTask else it }
        val existingBlockIds = base.blocks.mapTo(mutableSetOf()) { it.id }
        val missingBlocks = originalBlocks.filterNot { it.id in existingBlockIds }
        return base.copy(
            tasks = restoredTasks,
            blocks = base.blocks + missingBlocks,
        )
    }

    companion object {
        const val ERROR_COMPLETE_FAILED = "Falha ao concluir · toque ↻"
    }
}

object LinityWidgetRuntime {
    @Volatile
    private var coordinator: WidgetTaskCoordinator? = null
    private val initLock = Any()

    fun getCoordinator(
        context: Context,
        onRender: suspend () -> Unit,
    ): WidgetTaskCoordinator {
        val appContext = context.applicationContext
        return coordinator ?: synchronized(initLock) {
            coordinator ?: WidgetTaskCoordinator(
                cacheStore = SharedPrefsWidgetCacheStore(appContext),
                apiFactory = {
                    val config = AndroidConfigStorage(appContext).load()
                    if (!config.isConfigured) {
                        null
                    } else {
                        RoutineWidgetTaskApi(
                            RoutineApiClient(
                                baseUrl = config.serverUrl,
                                token = config.authToken,
                            ),
                        )
                    }
                },
                onRender = onRender,
            ).also { coordinator = it }
        }
    }

    suspend fun refresh(context: Context, onRender: suspend () -> Unit) = withContext(Dispatchers.IO) {
        getCoordinator(context, onRender).refresh()
    }

    suspend fun completeTask(context: Context, taskId: String, onRender: suspend () -> Unit) = withContext(Dispatchers.IO) {
        getCoordinator(context, onRender).completeTask(taskId)
    }
}
