package com.pedro.routine

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.ChatMessageDto
import com.pedro.routine.model.Priority
import com.pedro.routine.model.ProposalKind
import com.pedro.routine.model.ProposalPayload
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.SseEvent
import com.pedro.routine.model.SUNDAY_FIRST_BACKEND_WEEKDAYS
import com.pedro.routine.model.backendWeekdayToSundayIndex
import com.pedro.routine.model.formatDatePt
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.sundayWeekDates
import com.pedro.routine.model.sundayWeekStart
import com.pedro.routine.model.weekdayShortPtFromBackend
import com.pedro.routine.network.parseSseFrame
import kotlinx.datetime.DayOfWeek
import kotlinx.datetime.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class RoutineSharedTests {

    @Test
    fun deserializesRustScheduleOverviewPayload() {
        val raw = """
        {
          "generated_at": "2026-12-28T22:00:00Z",
          "blocks": [
            {
              "id": "11111111-1111-1111-1111-111111111111",
              "kind": "task",
              "ref_id": "22222222-2222-2222-2222-222222222222",
              "course_id": null,
              "title": "TCC: Escrever capítulo de metodologia",
              "start_at": "2026-12-28T17:00:00Z",
              "end_at": "2026-12-28T19:00:00Z",
              "is_locked": false,
              "is_skipped": false,
              "absence_weight": 0,
              "status": "planned"
            }
          ],
          "projects": [
            {
              "id": "33333333-3333-3333-3333-333333333333",
              "name": "TCC",
              "description": "Monografia final",
              "priority": "critical",
              "color_token": "primary",
              "deadline_at": "2027-01-15T23:59:00Z",
              "status": "active",
              "created_at": "2026-12-20T12:00:00Z"
            }
          ],
          "tasks": [
            {
              "id": "22222222-2222-2222-2222-222222222222",
              "project_id": "33333333-3333-3333-3333-333333333333",
              "parent_task_id": null,
              "title": "Escrever capítulo de metodologia",
              "notes": "",
              "estimated_minutes": 180,
              "actual_minutes": 60,
              "remaining_minutes": 120,
              "deadline_at": "2026-12-30T23:59:00Z",
              "priority_override": null,
              "min_chunk_minutes": 30,
              "max_chunk_minutes": 120,
              "status": "in_progress",
              "depends_on": [],
              "created_at": "2026-12-20T12:00:00Z"
            }
          ],
          "habits": [
            {
              "id": "44444444-4444-4444-4444-444444444444",
              "name": "Academia",
              "priority": "medium",
              "duration_minutes": 75,
              "target_per_week": 4,
              "min_per_week": 3,
              "max_per_day": 1,
              "allowed_windows": [{"start_minute": 360, "end_minute": 1320}],
              "preferred_windows": [],
              "color_token": "secondary",
              "active": true,
              "created_at": "2026-12-20T12:00:00Z"
            }
          ],
          "courses": [
            {
              "course": {
                "id": "55555555-5555-5555-5555-555555555555",
                "code": "SI",
                "name": "Sistemas de Informação",
                "professor": "Prof. Silva",
                "total_semester_classes": 60,
                "max_absence_percent": 0.25,
                "absences_used": 4,
                "safety_buffer_classes": 2,
                "importance": 2,
                "room": "B-201"
              },
              "sessions": [
                {
                  "id": "66666666-6666-6666-6666-666666666666",
                  "course_id": "55555555-5555-5555-5555-555555555555",
                  "weekday": 1,
                  "start_minute": 1140,
                  "end_minute": 1260,
                  "absence_weight": 2,
                  "semester_start": null,
                  "semester_end": null
                }
              ],
              "budget": {
                "max_absences": 15,
                "used": 4,
                "remaining_total": 11,
                "remaining_safe": 9,
                "utilization_pct": 0.26666668
              }
            }
          ],
          "fixed_routines": [],
          "pending_proposals": [
            {
              "id": "77777777-7777-7777-7777-777777777777",
              "kind": "class_skip",
              "summary_pt": "Sugestão de dispensa de SI para fechar TCC",
              "payload": {
                "type": "class_skip",
                "candidates": [
                  {
                    "course_id": "55555555-5555-5555-5555-555555555555",
                    "course_name": "Sistemas de Informação",
                    "block_id": "88888888-8888-8888-8888-888888888888",
                    "start_at": "2026-12-29T22:00:00Z",
                    "end_at": "2026-12-30T00:00:00Z",
                    "absence_weight": 2,
                    "absences_used_after": 6,
                    "max_absences": 15,
                    "remaining_safe_skips_after": 7,
                    "reason_pt": "Libera 120 min em Sistemas de Informação"
                  }
                ],
                "target_task_ids": ["22222222-2222-2222-2222-222222222222"]
              },
              "status": "pending",
              "created_at": "2026-12-28T21:00:00Z"
            }
          ],
          "recent_changesets": []
        }
        """.trimIndent()

        val overview = RoutineJson.decodeFromString<ScheduleOverview>(raw)
        assertEquals(1, overview.blocks.size)
        assertEquals(BlockKind.TASK, overview.blocks.first().kind)
        assertEquals(Priority.CRITICAL, overview.projects.first().priority)
        assertEquals(4, overview.habits.first().targetPerWeek)
        assertEquals(9, overview.courses.first().budget.remainingSafe)

        val proposal = overview.pendingProposals.first()
        assertEquals(ProposalKind.CLASS_SKIP, proposal.kind)
        val payload = assertIs<ProposalPayload.ClassSkip>(proposal.payload)
        assertEquals(1, payload.candidates.size)
        assertEquals("Sistemas de Informação", payload.candidates.first().courseName)
    }

    @Test
    fun parsesChatHistoryAndSseFrames() {
        val chatJson = """
        [
          {
            "id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
            "source": "agent_whatsapp",
            "role": "user",
            "content": "Atrasei 1h no TCC",
            "created_at": "2026-12-28T20:10:00Z"
          }
        ]
        """.trimIndent()
        val msgs = RoutineJson.decodeFromString<List<ChatMessageDto>>(chatJson)
        assertEquals(1, msgs.size)
        assertEquals("agent_whatsapp", msgs.first().source)

        val sseFrame = """data: {"event":"schedule_updated","data":{"changeset_id":null,"summary_pt":"Semana ajustada"}}"""
        val ev = parseSseFrame(sseFrame)
        assertNotNull(ev)
        val updated = assertIs<SseEvent.ScheduleUpdated>(ev)
        assertEquals("Semana ajustada", updated.summaryPt)

        assertNull(parseSseFrame(": keep-alive"))
    }

    @Test
    fun sundayFirstCalendarAndPtBrFormatting() {
        // 2026-12-28 is Monday -> Sunday week start must be 2026-12-27
        val monday = LocalDate(2026, 12, 28)
        val weekStart = sundayWeekStart(monday)
        assertEquals(LocalDate(2026, 12, 27), weekStart)
        assertEquals(DayOfWeek.SUNDAY, weekStart.dayOfWeek)

        val dates = sundayWeekDates(monday, weekOffset = 0)
        assertEquals(7, dates.size)
        assertEquals(DayOfWeek.SUNDAY, dates.first().dayOfWeek)
        assertEquals(DayOfWeek.SATURDAY, dates.last().dayOfWeek)

        assertEquals(listOf(6, 0, 1, 2, 3, 4, 5), SUNDAY_FIRST_BACKEND_WEEKDAYS)
        assertEquals(0, backendWeekdayToSundayIndex(6)) // Sun -> 0
        assertEquals(1, backendWeekdayToSundayIndex(0)) // Mon -> 1
        assertEquals("Dom", weekdayShortPtFromBackend(6))
        assertEquals("Seg", weekdayShortPtFromBackend(0))
        assertEquals("Segunda, 28 de dezembro", formatDatePt(monday))
        assertEquals("1h 15min", formatDurationMinutes(75))
    }
}
