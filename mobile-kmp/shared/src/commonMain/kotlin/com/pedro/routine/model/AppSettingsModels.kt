package com.pedro.routine.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

enum class AppModule(
    val key: String,
    val titlePt: String,
    val shortDescriptionPt: String,
) {
    PROJECTS(
        key = "projects",
        titlePt = "Projetos e Tarefas",
        shortDescriptionPt = "Organize metas maiores em tarefas com estimativas e progresso.",
    ),
    HABITS(
        key = "habits",
        titlePt = "Hábitos",
        shortDescriptionPt = "Acompanhe atividades recorrentes da semana como leitura ou estudo.",
    ),
    COURSES(
        key = "courses",
        titlePt = "Aulas e Faltas",
        shortDescriptionPt = "Importe a grade horária em PDF e controle o saldo de faltas.",
    ),
    WORKOUTS(
        key = "workouts",
        titlePt = "Academia",
        shortDescriptionPt = "Ficha de treino, cargas, séries e sequência semanal de treinos.",
    ),
    LISTS(
        key = "lists",
        titlePt = "Listas",
        shortDescriptionPt = "Salve livros, podcasts, vídeos e filmes para ler, ouvir ou assistir.",
    ),
    HYDRATION(
        key = "hydration",
        titlePt = "Hidratação",
        shortDescriptionPt = "Meta diária de água, registro em 1 toque e lembretes inteligentes.",
    ),
    AGENT(
        key = "agent",
        titlePt = "Agente IA",
        shortDescriptionPt = "Converse em linguagem natural para ajustar rotina, tarefas e indicações.",
    ),
}

@Serializable
data class FeatureModules(
    val agent: Boolean = true,
    val projects: Boolean = true,
    val habits: Boolean = true,
    val courses: Boolean = true,
    val workouts: Boolean = true,
    val lists: Boolean = true,
    val hydration: Boolean = true,
) {
    fun isEnabled(module: AppModule): Boolean = when (module) {
        AppModule.AGENT -> agent
        AppModule.PROJECTS -> projects
        AppModule.HABITS -> habits
        AppModule.COURSES -> courses
        AppModule.WORKOUTS -> workouts
        AppModule.LISTS -> lists
        AppModule.HYDRATION -> hydration
    }

    fun withModule(module: AppModule, enabled: Boolean): FeatureModules = when (module) {
        AppModule.AGENT -> copy(agent = enabled)
        AppModule.PROJECTS -> copy(projects = enabled)
        AppModule.HABITS -> copy(habits = enabled)
        AppModule.COURSES -> copy(courses = enabled)
        AppModule.WORKOUTS -> copy(workouts = enabled)
        AppModule.LISTS -> copy(lists = enabled)
        AppModule.HYDRATION -> copy(hydration = enabled)
    }

    val anyPlanSubmoduleEnabled: Boolean
        get() = projects || habits || courses

    val enabledCount: Int
        get() = AppModule.entries.count { isEnabled(it) }

    fun toUpdatePayload(): UpdateFeatureModules = UpdateFeatureModules(
        agent = agent,
        projects = projects,
        habits = habits,
        courses = courses,
        workouts = workouts,
        lists = lists,
        hydration = hydration,
    )
}

@Serializable
data class AppSettings(
    @SerialName("auto_reschedule_enabled") val autoRescheduleEnabled: Boolean = true,
    val modules: FeatureModules = FeatureModules(),
    @SerialName("updated_at") val updatedAt: String = "",
)

@Serializable
data class UpdateFeatureModules(
    val agent: Boolean? = null,
    val projects: Boolean? = null,
    val habits: Boolean? = null,
    val courses: Boolean? = null,
    val workouts: Boolean? = null,
    val lists: Boolean? = null,
    val hydration: Boolean? = null,
) {
    companion object {
        fun single(module: AppModule, enabled: Boolean): UpdateFeatureModules = when (module) {
            AppModule.AGENT -> UpdateFeatureModules(agent = enabled)
            AppModule.PROJECTS -> UpdateFeatureModules(projects = enabled)
            AppModule.HABITS -> UpdateFeatureModules(habits = enabled)
            AppModule.COURSES -> UpdateFeatureModules(courses = enabled)
            AppModule.WORKOUTS -> UpdateFeatureModules(workouts = enabled)
            AppModule.LISTS -> UpdateFeatureModules(lists = enabled)
            AppModule.HYDRATION -> UpdateFeatureModules(hydration = enabled)
        }
    }
}

@Serializable
data class UpdateAppSettingsRequest(
    @SerialName("auto_reschedule_enabled") val autoRescheduleEnabled: Boolean? = null,
    val modules: UpdateFeatureModules? = null,
)

enum class QuickAddTab(val labelPt: String) {
    TASK("Tarefa"),
    LIST("Lista"),
    AGENT("Agente"),
    MORE("Mais"),
}

fun visibleQuickAddTabs(
    modules: FeatureModules,
    hasFocusBlock: Boolean,
): List<QuickAddTab> = buildList {
    if (modules.projects) add(QuickAddTab.TASK)
    if (modules.lists) add(QuickAddTab.LIST)
    if (modules.agent) add(QuickAddTab.AGENT)
    if (modules.projects || modules.habits || modules.courses || hasFocusBlock) {
        add(QuickAddTab.MORE)
    }
}

/**
 * Resolves onboarding completion for migrations:
 * - If explicitly stored in SharedPreferences, honors the stored value.
 * - If missing (existing app upgrade), skips onboarding when [authToken] is already configured.
 */
fun resolveOnboardingCompleted(storedFlag: Boolean?, authToken: String): Boolean =
    storedFlag ?: authToken.isNotBlank()

/**
 * Prevents incoming server settings (SSE or GET fallback) from overwriting local
 * preferences while an offline onboarding/local sync is still pending upload.
 */
fun shouldApplyIncomingServerSettings(pendingSettingsSync: Boolean): Boolean =
    !pendingSettingsSync

/**
 * Normalizes onboarding credentials on completion; clears the token when the user
 * explicitly opted to configure the server later so unprobed credentials are never
 * used to overwrite existing server preferences.
 */
fun resolveOnboardingSubmitCredentials(
    serverUrl: String,
    authToken: String,
    skippedServer: Boolean,
): Pair<String, String> {
    val cleanUrl = serverUrl.trim().trimEnd('/')
    val cleanToken = if (skippedServer) "" else authToken.trim()
    return cleanUrl to cleanToken
}

data class OnboardingProbeResult(
    val success: Boolean,
    val llmProvider: String = "",
    val settings: AppSettings? = null,
    val errorMessage: String? = null,
)
