package com.pedro.routine

import com.pedro.routine.model.AppModule
import com.pedro.routine.model.AppSettings
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.QuickAddTab
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.SseEvent
import com.pedro.routine.model.resolveOnboardingCompleted
import com.pedro.routine.model.resolveOnboardingSubmitCredentials
import com.pedro.routine.model.shouldApplyIncomingServerSettings
import com.pedro.routine.model.visibleQuickAddTabs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

class AppSettingsModelsTest {

    @Test
    fun decodesAppSettingsAndDefaultsMissingModulesToTrue() {
        val raw = """
            {
              "auto_reschedule_enabled": false,
              "modules": {
                "hydration": false,
                "courses": false
              },
              "updated_at": "2027-01-01T15:00:00Z"
            }
        """.trimIndent()
        val decoded = RoutineJson.decodeFromString<AppSettings>(raw)
        assertFalse(decoded.autoRescheduleEnabled)
        assertFalse(decoded.modules.hydration)
        assertFalse(decoded.modules.courses)
        assertTrue(decoded.modules.agent)
        assertTrue(decoded.modules.projects)
        assertTrue(decoded.modules.habits)
        assertTrue(decoded.modules.workouts)
        assertTrue(decoded.modules.lists)
    }

    @Test
    fun decodesSettingsUpdatedSseEvent() {
        val raw = """
            {
              "event": "settings_updated",
              "data": {
                "settings": {
                  "auto_reschedule_enabled": false,
                  "modules": {
                    "agent": false,
                    "projects": true,
                    "habits": true,
                    "courses": true,
                    "workouts": false,
                    "lists": true,
                    "hydration": true
                  },
                  "updated_at": "2027-01-01T15:00:00Z"
                }
              }
            }
        """.trimIndent()
        val ev = SseEvent.decodeFromJson(raw)
        val updated = assertIs<SseEvent.SettingsUpdated>(ev)
        assertFalse(updated.settings.autoRescheduleEnabled)
        assertFalse(updated.settings.modules.agent)
        assertFalse(updated.settings.modules.workouts)
        assertTrue(updated.settings.modules.hydration)
    }

    @Test
    fun featureModulesTogglePreservesOtherFlags() {
        val initial = FeatureModules()
        val updated = initial.withModule(AppModule.HYDRATION, false)
        assertFalse(updated.isEnabled(AppModule.HYDRATION))
        assertTrue(updated.isEnabled(AppModule.PROJECTS))
        assertTrue(updated.isEnabled(AppModule.HABITS))
        assertTrue(updated.isEnabled(AppModule.COURSES))
        assertTrue(updated.isEnabled(AppModule.WORKOUTS))
        assertTrue(updated.isEnabled(AppModule.LISTS))
        assertTrue(updated.isEnabled(AppModule.AGENT))
        assertEquals(6, updated.enabledCount)
    }

    @Test
    fun resolveOnboardingCompletedSkipsForExistingConfiguredInstalls() {
        assertTrue(resolveOnboardingCompleted(storedFlag = null, authToken = "existing-token"))
        assertFalse(resolveOnboardingCompleted(storedFlag = null, authToken = ""))
        assertFalse(resolveOnboardingCompleted(storedFlag = null, authToken = "   "))
        assertFalse(resolveOnboardingCompleted(storedFlag = false, authToken = "existing-token"))
        assertTrue(resolveOnboardingCompleted(storedFlag = true, authToken = ""))
    }

    @Test
    fun visibleQuickAddTabsHandlesAllDisabledCleanly() {
        val none = FeatureModules(
            agent = false,
            projects = false,
            habits = false,
            courses = false,
            workouts = false,
            lists = false,
            hydration = false,
        )
        assertEquals(emptyList(), visibleQuickAddTabs(none, hasFocusBlock = false))
        assertEquals(listOf(QuickAddTab.MORE), visibleQuickAddTabs(none, hasFocusBlock = true))

        val onlyLists = none.withModule(AppModule.LISTS, true)
        assertEquals(listOf(QuickAddTab.LIST), visibleQuickAddTabs(onlyLists, hasFocusBlock = false))

        val all = FeatureModules()
        assertEquals(
            listOf(QuickAddTab.TASK, QuickAddTab.LIST, QuickAddTab.AGENT, QuickAddTab.MORE),
            visibleQuickAddTabs(all, hasFocusBlock = false),
        )
    }

    @Test
    fun pendingSettingsSyncBlocksServerOverwriteUntilPatchSucceeds() {
        assertFalse(shouldApplyIncomingServerSettings(pendingSettingsSync = true))
        assertTrue(shouldApplyIncomingServerSettings(pendingSettingsSync = false))
    }

    @Test
    fun resolveOnboardingSubmitCredentialsClearsTokenWhenServerStepSkipped() {
        val skipped = resolveOnboardingSubmitCredentials(
            serverUrl = "http://100.64.0.1:8080",
            authToken = "typed-unprobed-token",
            skippedServer = true,
        )
        assertEquals("", skipped.second)

        val kept = resolveOnboardingSubmitCredentials(
            serverUrl = "  http://100.64.0.1:8080/ ",
            authToken = "  valid-token ",
            skippedServer = false,
        )
        assertEquals("http://100.64.0.1:8080", kept.first)
        assertEquals("valid-token", kept.second)
    }
}
