package com.pedro.routine

import com.pedro.routine.model.MediaCounts
import com.pedro.routine.model.MediaItem
import com.pedro.routine.model.MediaKind
import com.pedro.routine.model.MediaListResponse
import com.pedro.routine.model.MediaStatus
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.buildMediaHomeHighlight
import com.pedro.routine.model.filterMediaItems
import com.pedro.routine.model.formatTagsInput
import com.pedro.routine.model.parseTagsInput
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class MediaHelpersTest {

    @Test
    fun testMediaListResponseDeserialization() {
        val raw = """
            {
              "items": [
                {
                  "id": "11111111-1111-1111-1111-111111111111",
                  "kind": "read",
                  "title": "Meditações",
                  "reason": "Para lidar com ansiedade e foco",
                  "url": "https://example.com/book",
                  "tags": ["estoicismo", "foco"],
                  "status": "in_progress",
                  "created_at": "2026-12-30T10:00:00Z",
                  "updated_at": "2026-12-30T11:00:00Z",
                  "completed_at": null
                }
              ],
              "counts": {
                "total_active": 3,
                "in_progress": 1,
                "active_read": 2,
                "active_listen": 1,
                "active_watch": 0,
                "done": 4
              }
            }
        """.trimIndent()

        val decoded = RoutineJson.decodeFromString(MediaListResponse.serializer(), raw)
        assertEquals(1, decoded.items.size)
        val item = decoded.items.first()
        assertEquals(MediaKind.READ, item.kind)
        assertEquals(MediaStatus.IN_PROGRESS, item.status)
        assertEquals("https://example.com/book", item.url)
        assertNull(item.completedAt)
        assertEquals(3, decoded.counts.totalActive)
        assertEquals(1, decoded.counts.inProgress)
        assertEquals(2, decoded.counts.activeRead)
        assertEquals(1, decoded.counts.activeListen)
        assertEquals(0, decoded.counts.activeWatch)
        assertEquals(4, decoded.counts.done)
    }

    @Test
    fun testFilterMediaItemsDiacriticsAndStatus() {
        val items = listOf(
            MediaItem(
                id = "1",
                kind = MediaKind.READ,
                title = "Design de Interfaces",
                reason = "Estética e foco em produtos digitais",
                url = null,
                tags = listOf("design", "ui"),
                status = MediaStatus.IN_PROGRESS,
                createdAt = "2026-12-30T10:00:00Z",
                updatedAt = "2026-12-30T10:00:00Z",
                completedAt = null,
            ),
            MediaItem(
                id = "2",
                kind = MediaKind.READ,
                title = "Filosofia Antiga",
                reason = "Entender ética clássica",
                url = null,
                tags = listOf("filosofia"),
                status = MediaStatus.QUEUED,
                createdAt = "2026-12-29T10:00:00Z",
                updatedAt = "2026-12-29T10:00:00Z",
                completedAt = null,
            ),
            MediaItem(
                id = "3",
                kind = MediaKind.WATCH,
                title = "Documentário Estética",
                reason = "Já assistido",
                url = null,
                tags = emptyList(),
                status = MediaStatus.DONE,
                createdAt = "2026-12-28T10:00:00Z",
                updatedAt = "2026-12-28T10:00:00Z",
                completedAt = "2026-12-29T12:00:00Z",
            ),
        )

        val activeRead = filterMediaItems(items, kindFilter = MediaKind.READ, showDone = false, query = "")
        assertEquals(listOf("1", "2"), activeRead.map { it.id })

        val diacriticHit = filterMediaItems(items, kindFilter = null, showDone = false, query = "estetica")
        assertEquals(listOf("1"), diacriticHit.map { it.id })

        val tagHit = filterMediaItems(items, kindFilter = null, showDone = false, query = "FILOSOFIA")
        assertEquals(listOf("2"), tagHit.map { it.id })

        val doneOnly = filterMediaItems(items, kindFilter = null, showDone = true, query = "")
        assertEquals(listOf("3"), doneOnly.map { it.id })
    }

    @Test
    fun testParseTagsInputNormalizesDedupesAndCaps() {
        assertEquals(listOf("foco", "tcc"), parseTagsInput("  Foco , foco, , TCC "))
        val twelve = (1..12).joinToString(",") { "tag-$it" }
        assertEquals(10, parseTagsInput(twelve).size)
        assertEquals("foco, tcc", formatTagsInput(listOf("foco", "tcc")))
    }

    @Test
    fun testBuildMediaHomeHighlight() {
        val counts = MediaCounts(
            totalActive = 3,
            inProgress = 3,
            activeRead = 2,
            activeListen = 1,
            activeWatch = 0,
            done = 1,
        )
        val inProg = (1..3).map { idx ->
            MediaItem(
                id = "$idx",
                kind = MediaKind.READ,
                title = "Livro $idx",
                reason = "Motivo $idx",
                url = null,
                tags = emptyList(),
                status = MediaStatus.IN_PROGRESS,
                createdAt = "2026-12-30T10:0$idx:00Z",
                updatedAt = "2026-12-30T10:0$idx:00Z",
                completedAt = null,
            )
        }
        val summaryWithInProg = buildMediaHomeHighlight(inProg, counts)
        assertEquals(2, summaryWithInProg.inProgressItems.size)
        assertNull(summaryWithInProg.latestQueuedItem)

        val queuedOnly = listOf(
            MediaItem(
                id = "q1",
                kind = MediaKind.LISTEN,
                title = "Podcast 1",
                reason = "Para ouvir na caminhada",
                url = null,
                tags = emptyList(),
                status = MediaStatus.QUEUED,
                createdAt = "2026-12-30T10:00:00Z",
                updatedAt = "2026-12-30T10:00:00Z",
                completedAt = null,
            ),
        )
        val summaryQueued = buildMediaHomeHighlight(
            queuedOnly,
            MediaCounts(totalActive = 1, inProgress = 0, activeRead = 0, activeListen = 1, activeWatch = 0, done = 0),
        )
        assertEquals(0, summaryQueued.inProgressItems.size)
        assertEquals("q1", summaryQueued.latestQueuedItem?.id)

        val emptySummary = buildMediaHomeHighlight(emptyList(), MediaCounts())
        assertEquals(0, emptySummary.totalActive)
        assertNull(emptySummary.latestQueuedItem)
    }
}
