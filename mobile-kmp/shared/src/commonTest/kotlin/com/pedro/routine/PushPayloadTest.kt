package com.pedro.routine

import com.pedro.routine.model.parsePushNotificationPayload
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class PushPayloadTest {

    @Test
    fun parsesStructuredUnifiedPushJson() {
        val raw = """
            {
              "kind": "reminder",
              "title": "Em 15 min: Cálculo II",
              "body": "Sala B12",
              "block_id": "11111111-1111-1111-1111-111111111111",
              "priority": 4
            }
        """.trimIndent()

        val parsed = parsePushNotificationPayload(raw)
        assertEquals("reminder", parsed.kind)
        assertEquals("Em 15 min: Cálculo II", parsed.title)
        assertEquals("Sala B12", parsed.body)
        assertEquals("11111111-1111-1111-1111-111111111111", parsed.blockId)
        assertEquals(4, parsed.priority)
    }

    @Test
    fun fallsBackToPlainTextPayload() {
        val parsed = parsePushNotificationPayload("Lembrete manual simples")
        assertEquals("Linity", parsed.title)
        assertEquals("Lembrete manual simples", parsed.body)
        assertNull(parsed.blockId)
    }
}
