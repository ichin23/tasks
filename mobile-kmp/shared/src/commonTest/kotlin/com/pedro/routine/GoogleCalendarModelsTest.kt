package com.pedro.routine

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.GoogleCalendarStatus
import com.pedro.routine.model.GooglePushMode
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.SseEvent
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.canEditOrDeleteDirectly
import com.pedro.routine.model.isGoogleReadOnly
import com.pedro.routine.model.pullableCalendars
import com.pedro.routine.model.writableCalendars
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

class GoogleCalendarModelsTest {

    @Test
    fun deserializesStatusAndFiltersPullableWritableCalendars() {
        val raw = """
            {
              "configured_on_server": true,
              "oauth_client_id": "123456.apps.googleusercontent.com",
              "connected": true,
              "account_email": "alice@example.com",
              "settings": {
                "enabled": true,
                "pull_enabled": true,
                "push_enabled": true,
                "push_mode": "per_project",
                "default_push_calendar_id": "linity-1",
                "push_tasks": true,
                "push_courses": true,
                "push_habits": true,
                "push_fixed": true,
                "push_sleep": false
              },
              "calendars": [
                {
                  "calendar_id": "primary",
                  "summary": "Principal",
                  "background_color": "#4285F4",
                  "is_primary": true,
                  "access_role": "owner",
                  "linity_owned": false,
                  "pull_enabled": true
                },
                {
                  "calendar_id": "holidays",
                  "summary": "Feriados",
                  "background_color": "#0B8043",
                  "is_primary": false,
                  "access_role": "reader",
                  "linity_owned": false,
                  "pull_enabled": false
                },
                {
                  "calendar_id": "linity-1",
                  "summary": "Linity",
                  "background_color": null,
                  "is_primary": false,
                  "access_role": "owner",
                  "linity_owned": true,
                  "pull_enabled": false
                }
              ],
              "project_maps": [
                {
                  "project_id": "p-1",
                  "google_calendar_id": "linity-2",
                  "auto_created": true,
                  "is_explicit_override": true
                }
              ],
              "read_only_block_ids": ["blk-ro"],
              "last_sync_at": "2027-01-01T15:00:00Z",
              "last_sync_error": null
            }
        """.trimIndent()

        val status = RoutineJson.decodeFromString<GoogleCalendarStatus>(raw)
        assertTrue(status.configuredOnServer)
        assertEquals("123456.apps.googleusercontent.com", status.oauthClientId)
        assertTrue(status.connected)
        assertEquals("alice@example.com", status.accountEmail)
        assertEquals(GooglePushMode.PER_PROJECT, status.settings.pushMode)
        assertFalse(status.settings.pushSleep)
        assertEquals(listOf("blk-ro"), status.readOnlyBlockIds)

        val pullable = status.calendars.pullableCalendars()
        assertEquals(listOf("primary", "holidays"), pullable.map { it.calendarId })

        val writable = status.calendars.writableCalendars()
        assertEquals(listOf("primary", "linity-1"), writable.map { it.calendarId })
    }

    @Test
    fun canEditOrDeleteDirectlyAllowsStandaloneWritableAndBlocksReadOnlyOrLinkedBlocks() {
        val base = TimeBlock(
            id = "blk-1",
            kind = BlockKind.PERSONAL,
            refId = null,
            courseId = null,
            title = "Reunião",
            startAt = "2027-01-02T14:00:00Z",
            endAt = "2027-01-02T15:00:00Z",
            isLocked = true,
            status = BlockStatus.PLANNED,
        )
        val roSet = setOf("blk-ro")
        assertTrue(base.canEditOrDeleteDirectly(roSet))
        assertFalse(base.isGoogleReadOnly(roSet))

        val roBlk = base.copy(id = "blk-ro")
        assertFalse(roBlk.canEditOrDeleteDirectly(roSet))
        assertTrue(roBlk.isGoogleReadOnly(roSet))

        val linkedTask = base.copy(id = "blk-task", kind = BlockKind.TASK, refId = "task-1")
        assertFalse(linkedTask.canEditOrDeleteDirectly(roSet))
        assertFalse(linkedTask.isGoogleReadOnly(roSet))
    }

    @Test
    fun parsesGoogleCalendarUpdatedSseEvent() {
        val raw = """
            {
              "event": "google_calendar_updated",
              "data": {
                "connected": true,
                "account_email": "alice@example.com",
                "last_sync_at": "2027-01-01T15:00:00Z",
                "last_sync_error": null
              }
            }
        """.trimIndent()
        val decoded = SseEvent.decodeFromJson(raw)
        val ev = assertIs<SseEvent.GoogleCalendarUpdated>(decoded)
        assertTrue(ev.connected)
        assertEquals("alice@example.com", ev.accountEmail)
    }
}
