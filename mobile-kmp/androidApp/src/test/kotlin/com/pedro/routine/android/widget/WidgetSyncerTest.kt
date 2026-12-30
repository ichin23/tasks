package com.pedro.routine.android.widget

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.Task
import com.pedro.routine.model.TaskStatus
import com.pedro.routine.model.TimeBlock
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

private class InMemoryWidgetCacheStore(initial: WidgetCacheState = WidgetCacheState()) : WidgetCacheStore {
    var state: WidgetCacheState = initial
    val history = mutableListOf<WidgetCacheState>()

    override fun load(): WidgetCacheState = state

    override fun save(state: WidgetCacheState) {
        this.state = state
        history.add(state)
    }
}

class WidgetSyncerTest {
    private val sampleProject = Project(id = "p1", name = "TCC", priority = Priority.HIGH)
    private val sampleTask = Task(id = "t1", projectId = "p1", title = "Revisar capítulo", estimatedMinutes = 60)
    private val sampleBlock = TimeBlock(
        id = "b1",
        kind = BlockKind.TASK,
        refId = "t1",
        title = "Revisar capítulo",
        startAt = "2026-12-29T19:00:00Z",
        endAt = "2026-12-29T20:00:00Z",
    )
    private val initialOverview = ScheduleOverview(
        generatedAt = "2026-12-29T18:00:00Z",
        blocks = listOf(sampleBlock),
        projects = listOf(sampleProject),
        tasks = listOf(sampleTask),
    )

    @Test
    fun completeTaskOptimisticallyRemovesAndSyncsOnSuccess() = runTest {
        val store = InMemoryWidgetCacheStore(
            WidgetCacheState(overview = initialOverview, lastSyncedEpochMs = 1_000L),
        )
        val completedIds = mutableListOf<String>()
        var renderCount = 0
        val serverAfter = initialOverview.copy(
            generatedAt = "2026-12-29T18:05:00Z",
            blocks = emptyList(),
            tasks = listOf(sampleTask.copy(status = TaskStatus.DONE, remainingMinutes = 0)),
        )
        val fakeApi = object : WidgetTaskApi {
            override suspend fun fetchOverview(): ScheduleOverview = serverAfter
            override suspend fun completeTask(taskId: String) {
                completedIds += taskId
            }
            override fun close() = Unit
        }
        val coordinator = WidgetTaskCoordinator(
            cacheStore = store,
            apiFactory = { fakeApi },
            onRender = { renderCount++ },
            clockMs = { 5_000L },
        )

        coordinator.completeTask("t1")

        assertEquals(listOf("t1"), completedIds)
        assertEquals(2, renderCount)
        // Render #1 removed the task optimistically
        assertEquals(TaskStatus.DONE, store.history.first().overview?.tasks?.single()?.status)
        // Render #2 stored refreshed overview from server
        assertEquals("2026-12-29T18:05:00Z", store.state.overview?.generatedAt)
        assertEquals(5_000L, store.state.lastSyncedEpochMs)
        assertFalse(store.state.isOffline)
        assertNull(store.state.lastError)
    }

    @Test
    fun completeTaskRollsBackAndSetsErrorOnApiFailure() = runTest {
        val store = InMemoryWidgetCacheStore(
            WidgetCacheState(overview = initialOverview, lastSyncedEpochMs = 1_000L),
        )
        var renderCount = 0
        val failingApi = object : WidgetTaskApi {
            override suspend fun fetchOverview(): ScheduleOverview = initialOverview
            override suspend fun completeTask(taskId: String) {
                throw IOException("timeout")
            }
            override fun close() = Unit
        }
        val coordinator = WidgetTaskCoordinator(
            cacheStore = store,
            apiFactory = { failingApi },
            onRender = { renderCount++ },
            clockMs = { 9_000L },
        )

        coordinator.completeTask("t1")

        assertEquals(2, renderCount)
        // Restored original pending task after failure
        assertEquals(TaskStatus.TODO, store.state.overview?.tasks?.single()?.status)
        assertEquals(1, store.state.overview?.blocks?.size)
        assertEquals("Falha ao concluir · toque ↻", store.state.lastError)
    }

    @Test
    fun duplicateConcurrentCompleteTaskIsIgnored() = runTest {
        val store = InMemoryWidgetCacheStore(
            WidgetCacheState(overview = initialOverview, lastSyncedEpochMs = 1_000L),
        )
        val gate = CompletableDeferred<Unit>()
        var apiCalls = 0
        val slowApi = object : WidgetTaskApi {
            override suspend fun fetchOverview(): ScheduleOverview = initialOverview.copy(tasks = emptyList(), blocks = emptyList())
            override suspend fun completeTask(taskId: String) {
                apiCalls++
                gate.await()
            }
            override fun close() = Unit
        }
        val coordinator = WidgetTaskCoordinator(
            cacheStore = store,
            apiFactory = { slowApi },
            onRender = {},
            clockMs = { 7_000L },
        )

        val first = async { coordinator.completeTask("t1") }
        val second = async { coordinator.completeTask("t1") }
        testScheduler.runCurrent()
        gate.complete(Unit)
        first.await()
        second.await()

        assertEquals(1, apiCalls)
    }

    @Test
    fun refreshFailurePreservesCachedOverviewAndMarksOffline() = runTest {
        val store = InMemoryWidgetCacheStore(
            WidgetCacheState(overview = initialOverview, lastSyncedEpochMs = 1_000L, isOffline = false),
        )
        var renderCount = 0
        val offlineApi = object : WidgetTaskApi {
            override suspend fun fetchOverview(): ScheduleOverview {
                throw IOException("unreachable")
            }
            override suspend fun completeTask(taskId: String) = Unit
            override fun close() = Unit
        }
        val coordinator = WidgetTaskCoordinator(
            cacheStore = store,
            apiFactory = { offlineApi },
            onRender = { renderCount++ },
            clockMs = { 8_000L },
        )

        coordinator.refresh()

        assertEquals(1, renderCount)
        assertEquals(initialOverview, store.state.overview)
        assertTrue(store.state.isOffline)
        assertEquals(1_000L, store.state.lastSyncedEpochMs)
    }

    @Test
    fun duplicateConcurrentCompleteTaskDoesNotCreateExtraApiClients() = runTest {
        val store = InMemoryWidgetCacheStore(
            WidgetCacheState(overview = initialOverview, lastSyncedEpochMs = 1_000L),
        )
        val gate = CompletableDeferred<Unit>()
        var apiFactoryCalls = 0
        val coordinator = WidgetTaskCoordinator(
            cacheStore = store,
            apiFactory = {
                apiFactoryCalls++
                object : WidgetTaskApi {
                    override suspend fun fetchOverview(): ScheduleOverview = initialOverview.copy(tasks = emptyList(), blocks = emptyList())
                    override suspend fun completeTask(taskId: String) {
                        gate.await()
                    }
                    override fun close() = Unit
                }
            },
            onRender = {},
            clockMs = { 7_000L },
        )

        val first = async { coordinator.completeTask("t1") }
        val second = async { coordinator.completeTask("t1") }
        testScheduler.runCurrent()
        gate.complete(Unit)
        first.await()
        second.await()

        assertEquals(1, apiFactoryCalls)
    }

    @Test
    fun throwingOptimisticOnRenderReleasesGuardClosesApiAndAllowsRetry() = runTest {
        val store = InMemoryWidgetCacheStore(
            WidgetCacheState(overview = initialOverview, lastSyncedEpochMs = 1_000L),
        )
        var shouldThrowOnRender = true
        var apiCalls = 0
        var closeCalls = 0
        val coordinator = WidgetTaskCoordinator(
            cacheStore = store,
            apiFactory = {
                object : WidgetTaskApi {
                    override suspend fun fetchOverview(): ScheduleOverview =
                        initialOverview.copy(tasks = listOf(sampleTask.copy(status = TaskStatus.DONE, remainingMinutes = 0)), blocks = emptyList())
                    override suspend fun completeTask(taskId: String) {
                        apiCalls++
                    }
                    override fun close() {
                        closeCalls++
                    }
                }
            },
            onRender = {
                if (shouldThrowOnRender) {
                    shouldThrowOnRender = false
                    throw IllegalStateException("IPC failure")
                }
            },
            clockMs = { 9_000L },
        )

        runCatching { coordinator.completeTask("t1") }
        // Even if the first optimistic render failed, the guard was released, API was closed, and task was restored
        assertEquals(1, closeCalls)
        assertEquals(TaskStatus.TODO, store.state.overview?.tasks?.single()?.status)

        // Subsequent tap must succeed (not permanently wedged in inFlightTaskIds)
        coordinator.completeTask("t1")
        assertEquals(1, apiCalls)
        assertEquals(TaskStatus.DONE, store.state.overview?.tasks?.single()?.status)
    }

    @Test
    fun refreshTimeoutMarksOfflineAndRendersInsteadOfSwallowingState() = runTest {
        val store = InMemoryWidgetCacheStore(
            WidgetCacheState(overview = initialOverview, lastSyncedEpochMs = 1_000L, isOffline = false),
        )
        var renderCount = 0
        val hangingApi = object : WidgetTaskApi {
            override suspend fun fetchOverview(): ScheduleOverview = withTimeout(10L) {
                delay(5_000L)
                initialOverview
            }
            override suspend fun completeTask(taskId: String) = Unit
            override fun close() = Unit
        }
        val coordinator = WidgetTaskCoordinator(
            cacheStore = store,
            apiFactory = { hangingApi },
            onRender = { renderCount++ },
            clockMs = { 8_000L },
        )

        coordinator.refresh()

        assertEquals(1, renderCount)
        assertTrue(store.state.isOffline)
        assertEquals(initialOverview, store.state.overview)
    }
}
