package com.pedro.routine.android

import android.content.Context
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.resolveOnboardingCompleted
import com.pedro.routine.state.ConfigStorage
import com.pedro.routine.state.RoutineAppConfig

/**
 * Shared preference storage for Linity server URL, bearer token, UI theme,
 * onboarding status, and cached feature preferences.
 * Used by both [MainActivity] and the home screen widget so credentials and theme never drift.
 */
class AndroidConfigStorage(context: Context) : ConfigStorage {
    private val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun load(): RoutineAppConfig {
        val authToken = prefs.getString(KEY_AUTH_TOKEN, "").orEmpty()
        val storedOnboarding = if (prefs.contains(KEY_ONBOARDING_COMPLETED)) {
            prefs.getBoolean(KEY_ONBOARDING_COMPLETED, false)
        } else {
            null
        }
        return RoutineAppConfig(
            serverUrl = prefs.getString(KEY_SERVER_URL, DEFAULT_SERVER_URL).orEmpty(),
            authToken = authToken,
            darkTheme = prefs.getBoolean(KEY_DARK_THEME, true),
            hideSleepInWeek = prefs.getBoolean(KEY_HIDE_SLEEP, true),
            onboardingCompleted = resolveOnboardingCompleted(storedOnboarding, authToken),
            autoRescheduleEnabled = prefs.getBoolean(KEY_AUTO_RESCHEDULE, true),
            modules = FeatureModules(
                agent = prefs.getBoolean(KEY_MOD_AGENT, true),
                projects = prefs.getBoolean(KEY_MOD_PROJECTS, true),
                habits = prefs.getBoolean(KEY_MOD_HABITS, true),
                courses = prefs.getBoolean(KEY_MOD_COURSES, true),
                workouts = prefs.getBoolean(KEY_MOD_WORKOUTS, true),
                lists = prefs.getBoolean(KEY_MOD_LISTS, true),
                hydration = prefs.getBoolean(KEY_MOD_HYDRATION, true),
            ),
            pendingSettingsSync = prefs.getBoolean(KEY_PENDING_SETTINGS_SYNC, false),
        )
    }

    override fun save(config: RoutineAppConfig) {
        prefs.edit()
            .putString(KEY_SERVER_URL, config.serverUrl)
            .putString(KEY_AUTH_TOKEN, config.authToken)
            .putBoolean(KEY_DARK_THEME, config.darkTheme)
            .putBoolean(KEY_HIDE_SLEEP, config.hideSleepInWeek)
            .putBoolean(KEY_ONBOARDING_COMPLETED, config.onboardingCompleted)
            .putBoolean(KEY_AUTO_RESCHEDULE, config.autoRescheduleEnabled)
            .putBoolean(KEY_MOD_AGENT, config.modules.agent)
            .putBoolean(KEY_MOD_PROJECTS, config.modules.projects)
            .putBoolean(KEY_MOD_HABITS, config.modules.habits)
            .putBoolean(KEY_MOD_COURSES, config.modules.courses)
            .putBoolean(KEY_MOD_WORKOUTS, config.modules.workouts)
            .putBoolean(KEY_MOD_LISTS, config.modules.lists)
            .putBoolean(KEY_MOD_HYDRATION, config.modules.hydration)
            .putBoolean(KEY_PENDING_SETTINGS_SYNC, config.pendingSettingsSync)
            .apply()
    }

    companion object {
        const val PREFS_NAME = "routine_mobile_prefs"
        private const val DEFAULT_SERVER_URL = "http://100.64.0.1:8080"
        private const val KEY_SERVER_URL = "server_url"
        private const val KEY_AUTH_TOKEN = "auth_token"
        private const val KEY_DARK_THEME = "dark_theme"
        private const val KEY_HIDE_SLEEP = "hide_sleep_in_week"
        private const val KEY_ONBOARDING_COMPLETED = "onboarding_completed"
        private const val KEY_AUTO_RESCHEDULE = "auto_reschedule_enabled"
        private const val KEY_MOD_AGENT = "mod_agent"
        private const val KEY_MOD_PROJECTS = "mod_projects"
        private const val KEY_MOD_HABITS = "mod_habits"
        private const val KEY_MOD_COURSES = "mod_courses"
        private const val KEY_MOD_WORKOUTS = "mod_workouts"
        private const val KEY_MOD_LISTS = "mod_lists"
        private const val KEY_MOD_HYDRATION = "mod_hydration"
        private const val KEY_PENDING_SETTINGS_SYNC = "pending_settings_sync"
    }
}
