package com.pedro.routine.android.widget

import android.content.Context
import com.pedro.routine.android.AndroidConfigStorage
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.removeTaskOptimistically
import com.pedro.routine.network.RoutineApiClient
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

interface WidgetTaskApi {
    suspend fun fetchOverview(): ScheduleOverview
    suspend fun completeTask(taskId: String)
    fun close()
}

private class RoutineWidgetTaskApi(
    private val client: RoutineApiClient,
) : WidgetTaskApi {
    override suspend fun fetchOverview(): ScheduleOverview = client.overview()

    override suspend fun completeTask(taskId: String) {
        client.reportTaskProgress(taskId = taskId, markDone = true)
    }

    override fun close() {
        client.close()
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
                cacheStore.save(
                    WidgetCacheState(
                        overview = fresh,
                        lastSyncedEpochMs = clockMs(),
                        isOffline = false,
                        lastError = null,
                    ),
                )
            }
        } catch (ce: CancellationException) {
            throw ce
        } catch (_: Throwable) {
            guardMutex.withLock {
                val existing = cacheStore.load()
                cacheStore.save(
                    existing.copy(
                        isOffline = true,
                        lastError = null,
                    ),
                )
            }
        } finally {
            api.close()
        }
        onRender()
    }

    suspend fun completeTask(taskId: String) {
        if (taskId.isBlank()) return
        val api = apiFactory() ?: run {
            onRender()
            return
        }

        val originalTaskAndBlocks = guardMutex.withLock {
            if (!inFlightTaskIds.add(taskId)) {
                api.close()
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

        // Immediate optimistic render
        onRender()

        try {
            api.completeTask(taskId)
            // Task succeeded on server; refresh overview if reachable without rolling back if follow-up GET fails
            val refreshed = runCatching { api.fetchOverview() }.getOrNull()
            guardMutex.withLock {
                val latest = cacheStore.load()
                if (refreshed != null) {
                    cacheStore.save(
                        WidgetCacheState(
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
        } catch (ce: CancellationException) {
            throw ce
        } catch (_: Throwable) {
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
                        lastError = ERROR_COMPLETE_FAILED,
                    ),
                )
            }
        } finally {
            guardMutex.withLock {
                inFlightTaskIds.remove(taskId)
            }
            api.close()
        }

        onRender()
    }

    private fun restoreTaskIntoOverview(
        currentOverview: ScheduleOverview?,
        fallbackOverview: ScheduleOverview?,
        taskId: String,
        originalTask: com.pedro.routine.model.Task?,
        originalBlocks: List<com.pedro.routine.model.TimeBlock>,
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
