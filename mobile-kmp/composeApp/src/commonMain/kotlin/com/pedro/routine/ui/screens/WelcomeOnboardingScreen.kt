package com.pedro.routine.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.AppModule
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.GoogleCalendarStatus
import com.pedro.routine.model.GooglePushMode
import com.pedro.routine.model.OnboardingProbeResult
import com.pedro.routine.model.UpdateGoogleCalendarSettingsRequest
import com.pedro.routine.model.pullableCalendars
import com.pedro.routine.model.resolveOnboardingSubmitCredentials
import com.pedro.routine.notifications.shouldShowBlockedNotificationBanner
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.components.appModuleIcon
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.ExpressiveSprings
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.SegmentedPillTabs
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.atmosphericBackground
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono
import kotlinx.coroutines.launch

@Composable
fun WelcomeOnboardingScreen(
    state: RoutineUiState,
    canDismiss: Boolean,
    googleOAuthReturnId: Int = 0,
    onDismiss: () -> Unit,
    onPreviewDarkTheme: (Boolean) -> Unit,
    onProbeConnection: suspend (serverUrl: String, authToken: String) -> OnboardingProbeResult,
    onRefreshGoogleStatus: (serverUrl: String, authToken: String) -> Unit = { _, _ -> },
    onConnectGoogleCalendar: (serverUrl: String, authToken: String) -> Unit = { _, _ -> },
    onSaveGooglePreferences: (
        serverUrl: String,
        authToken: String,
        req: UpdateGoogleCalendarSettingsRequest,
        syncAfter: Boolean,
    ) -> Unit = { _, _, _, _ -> },
    onComplete: (
        serverUrl: String,
        authToken: String,
        darkTheme: Boolean,
        hideSleepInWeek: Boolean,
        autoRescheduleEnabled: Boolean,
        modules: FeatureModules,
    ) -> Unit,
    localNotificationUiState: LocalNotificationUiState? = null,
    onToggleLocalNotifications: (Boolean) -> Unit = {},
    onOpenNotificationSettings: () -> Unit = {},
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val scope = rememberCoroutineScope()

    var step by rememberSaveable { mutableIntStateOf(0) }
    var serverUrl by rememberSaveable { mutableStateOf(state.config.serverUrl) }
    var authToken by rememberSaveable { mutableStateOf(state.config.authToken) }
    var showToken by rememberSaveable { mutableStateOf(false) }

    var isProbing by remember { mutableStateOf(false) }
    var probeResult by remember { mutableStateOf<OnboardingProbeResult?>(null) }
    var lastProbedKey by rememberSaveable { mutableStateOf<String?>(null) }
    var skippedServerSetup by rememberSaveable { mutableStateOf(false) }

    var modules by remember { mutableStateOf(state.effectiveModules) }
    var darkTheme by rememberSaveable { mutableStateOf(state.config.darkTheme) }
    var autoReschedule by rememberSaveable { mutableStateOf(state.effectiveAutoReschedule) }
    var hideSleepInWeek by rememberSaveable { mutableStateOf(state.config.hideSleepInWeek) }
    var userEditedPreferences by rememberSaveable { mutableStateOf(false) }

    // Google Calendar draft preferences synced from server once connected
    val gcalStatus = state.googleCalendarStatus
    var gcalDraftInitialized by rememberSaveable { mutableStateOf(false) }
    var gcalSelectedPullIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    var gcalPushModeName by rememberSaveable { mutableStateOf(GooglePushMode.SINGLE_CALENDAR.name) }
    val gcalPushMode = if (gcalPushModeName == GooglePushMode.PER_PROJECT.name) {
        GooglePushMode.PER_PROJECT
    } else {
        GooglePushMode.SINGLE_CALENDAR
    }
    var gcalPushTasks by rememberSaveable { mutableStateOf(true) }
    var gcalPushCourses by rememberSaveable { mutableStateOf(true) }
    var gcalPushHabits by rememberSaveable { mutableStateOf(true) }
    var gcalPushFixed by rememberSaveable { mutableStateOf(true) }
    var gcalPushSleep by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(step, googleOAuthReturnId) {
        if (step == 3 && !skippedServerSetup && serverUrl.isNotBlank() && authToken.isNotBlank()) {
            onRefreshGoogleStatus(serverUrl, authToken)
        }
    }

    LaunchedEffect(gcalStatus?.connected, gcalStatus?.calendars) {
        if (gcalStatus != null && gcalStatus.connected && !gcalDraftInitialized) {
            val pullable = gcalStatus.calendars.pullableCalendars()
            val enabledIds = pullable.filter { it.pullEnabled }.map { it.calendarId }.toSet()
            gcalSelectedPullIds = enabledIds.ifEmpty {
                pullable.filter { it.isPrimary }.map { it.calendarId }.toSet()
            }
            gcalPushModeName = gcalStatus.settings.pushMode.name
            gcalPushTasks = gcalStatus.settings.pushTasks
            gcalPushCourses = gcalStatus.settings.pushCourses
            gcalPushHabits = gcalStatus.settings.pushHabits
            gcalPushFixed = gcalStatus.settings.pushFixed
            gcalPushSleep = gcalStatus.settings.pushSleep
            gcalDraftInitialized = true
        } else if (gcalStatus == null || !gcalStatus.connected) {
            gcalDraftInitialized = false
        }
    }

    fun currentCredsKey(): String = "${serverUrl.trim().trimEnd('/')}|${authToken.trim()}"

    fun applyProbeResult(result: OnboardingProbeResult, credsKey: String) {
        probeResult = result
        if (result.success) {
            lastProbedKey = credsKey
            skippedServerSetup = false
            val serverSettings = result.settings
            if (serverSettings != null && !userEditedPreferences) {
                modules = serverSettings.modules
                autoReschedule = serverSettings.autoRescheduleEnabled
            }
        }
    }

    fun runProbeAndOptionallyAdvance(advanceAfter: Boolean) {
        val credsKey = currentCredsKey()
        if (isProbing) return
        scope.launch {
            isProbing = true
            val res = onProbeConnection(serverUrl, authToken)
            applyProbeResult(res, credsKey)
            isProbing = false
            if (advanceAfter && res.success) {
                step = 1
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .atmosphericBackground()
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        // Top navigation + 4-step segmented progress indicator
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (step > 0) {
                    TactileCircleIconButton(
                        icon = RoutineIcons.Back,
                        contentDescription = "Passo anterior",
                        onClick = { step = (step - 1).coerceAtLeast(0) },
                    )
                } else {
                    Text(
                        text = "Linity",
                        style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.Bold),
                        color = cs.onSurface,
                    )
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "${step + 1} / 5",
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                    )
                    if (canDismiss) {
                        TextButton(onClick = onDismiss) {
                            Text("Fechar", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                repeat(5) { idx ->
                    val filled = idx <= step
                    val segColor by animateColorAsState(
                        targetValue = if (filled) cs.primary else cs.surfaceContainerHighest,
                        animationSpec = ExpressiveSprings.fastEffects(),
                        label = "onboarding_seg_$idx",
                    )
                    Box(
                        modifier = Modifier
                            .weight(if (idx == step) 1.5f else 1f)
                            .height(6.dp)
                            .clip(CircleShape)
                            .background(segColor),
                    )
                }
            }
        }

        // Step content with directional M3 Expressive transitions
        AnimatedContent(
            targetState = step,
            modifier = Modifier.weight(1f),
            transitionSpec = {
                val forward = targetState >= initialState
                val slideIn = slideInHorizontally(
                    animationSpec = ExpressiveSprings.defaultSpatial(),
                ) { width -> if (forward) width / 3 else -width / 3 }
                val slideOut = slideOutHorizontally(
                    animationSpec = ExpressiveSprings.defaultSpatial(),
                ) { width -> if (forward) -width / 4 else width / 4 }
                (slideIn + fadeIn(ExpressiveSprings.fastEffects())) togetherWith
                    (slideOut + fadeOut(ExpressiveSprings.fastEffects()))
            },
            label = "onboarding_step",
        ) { activeStep ->
            when (activeStep) {
                0 -> OnboardingServerStep(
                    serverUrl = serverUrl,
                    authToken = authToken,
                    showToken = showToken,
                    isProbing = isProbing,
                    probeResult = probeResult,
                    onServerUrlChange = {
                        serverUrl = it
                        probeResult = null
                        skippedServerSetup = false
                    },
                    onAuthTokenChange = {
                        authToken = it
                        probeResult = null
                        skippedServerSetup = false
                    },
                    onToggleShowToken = { showToken = !showToken },
                    onTestConnection = { runProbeAndOptionallyAdvance(advanceAfter = false) },
                )

                1 -> OnboardingModulesStep(
                    modules = modules,
                    onToggleModule = { mod, enabled ->
                        userEditedPreferences = true
                        modules = modules.withModule(mod, enabled)
                    },
                    onEnableAll = {
                        userEditedPreferences = true
                        modules = FeatureModules()
                    },
                )

                2 -> OnboardingStyleAndScheduleStep(
                    darkTheme = darkTheme,
                    autoReschedule = autoReschedule,
                    hideSleepInWeek = hideSleepInWeek,
                    onSelectDarkTheme = { dark ->
                        darkTheme = dark
                        onPreviewDarkTheme(dark)
                    },
                    onToggleAutoReschedule = {
                        userEditedPreferences = true
                        autoReschedule = it
                    },
                    onToggleHideSleep = { hideSleepInWeek = it },
                )

                3 -> OnboardingGoogleCalendarStep(
                    hasServerCreds = !skippedServerSetup && serverUrl.isNotBlank() && authToken.isNotBlank(),
                    status = gcalStatus,
                    selectedPullIds = gcalSelectedPullIds,
                    pushMode = gcalPushMode,
                    pushTasks = gcalPushTasks,
                    pushCourses = gcalPushCourses,
                    pushHabits = gcalPushHabits,
                    pushFixed = gcalPushFixed,
                    pushSleep = gcalPushSleep,
                    onConnect = { onConnectGoogleCalendar(serverUrl, authToken) },
                    onRefreshStatus = { onRefreshGoogleStatus(serverUrl, authToken) },
                    onTogglePullCalendar = { cid ->
                        gcalSelectedPullIds = if (cid in gcalSelectedPullIds) {
                            gcalSelectedPullIds - cid
                        } else {
                            gcalSelectedPullIds + cid
                        }
                    },
                    onSelectPushMode = { gcalPushModeName = it.name },
                    onTogglePushTasks = { gcalPushTasks = it },
                    onTogglePushCourses = { gcalPushCourses = it },
                    onTogglePushHabits = { gcalPushHabits = it },
                    onTogglePushFixed = { gcalPushFixed = it },
                    onTogglePushSleep = { gcalPushSleep = it },
                )

                else -> OnboardingFinishStep(
                    serverConnected = !skippedServerSetup && probeResult?.success == true,
                    hasServerCreds = !skippedServerSetup && serverUrl.isNotBlank() && authToken.isNotBlank(),
                    modules = modules,
                    autoReschedule = autoReschedule,
                    darkTheme = darkTheme,
                    googleCalendarEmail = gcalStatus?.takeIf { it.connected }?.accountEmail,
                    localNotificationUiState = localNotificationUiState,
                    onToggleLocalNotifications = onToggleLocalNotifications,
                    onOpenNotificationSettings = onOpenNotificationSettings,
                )
            }
        }

        // Bottom CTA footer
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            when (step) {
                0 -> {
                    val hasCreds = serverUrl.isNotBlank() && authToken.isNotBlank()
                    ExpressiveActionButton(
                        onClick = {
                            val key = currentCredsKey()
                            if (hasCreds && lastProbedKey != key) {
                                // Auto-probe server settings so returning users see their saved preferences
                                runProbeAndOptionallyAdvance(advanceAfter = true)
                            } else {
                                if (!hasCreds) {
                                    skippedServerSetup = true
                                }
                                step = 1
                            }
                        },
                        enabled = !isProbing,
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                        contentPadding = PaddingValues(vertical = 15.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = if (isProbing) "Verificando servidor..." else "Próximo",
                            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        )
                    }

                    TextButton(
                        onClick = {
                            skippedServerSetup = true
                            step = 1
                        },
                        enabled = !isProbing,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Configurar servidor depois", style = MaterialTheme.typography.labelLarge)
                    }
                }

                1, 2 -> {
                    ExpressiveActionButton(
                        onClick = { step = (step + 1).coerceAtMost(4) },
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                        contentPadding = PaddingValues(vertical = 15.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = "Continuar",
                            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        )
                    }
                }

                3 -> {
                    if (gcalStatus?.connected == true) {
                        ExpressiveActionButton(
                            onClick = {
                                onSaveGooglePreferences(
                                    serverUrl,
                                    authToken,
                                    UpdateGoogleCalendarSettingsRequest(
                                        enabled = true,
                                        pullEnabled = true,
                                        pushEnabled = true,
                                        pushMode = gcalPushMode,
                                        pushTasks = gcalPushTasks,
                                        pushCourses = gcalPushCourses,
                                        pushHabits = gcalPushHabits,
                                        pushFixed = gcalPushFixed,
                                        pushSleep = gcalPushSleep,
                                        pullCalendarIds = gcalSelectedPullIds.toList(),
                                    ),
                                    true,
                                )
                                step = 4
                            },
                            containerColor = cs.primary,
                            contentColor = cs.onPrimary,
                            contentPadding = PaddingValues(vertical = 15.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                text = "Salvar e sincronizar",
                                style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                            )
                        }
                        TextButton(
                            onClick = { step = 4 },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Continuar sem sincronizar agora", style = MaterialTheme.typography.labelLarge)
                        }
                    } else {
                        ExpressiveActionButton(
                            onClick = { step = 4 },
                            containerColor = cs.primary,
                            contentColor = cs.onPrimary,
                            contentPadding = PaddingValues(vertical = 15.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                text = if (gcalStatus?.configuredOnServer == true && !skippedServerSetup) {
                                    "Configurar depois"
                                } else {
                                    "Continuar"
                                },
                                style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                            )
                        }
                    }
                }

                else -> {
                    ExpressiveActionButton(
                        onClick = {
                            val (finalUrl, finalToken) = resolveOnboardingSubmitCredentials(
                                serverUrl = serverUrl,
                                authToken = authToken,
                                skippedServer = skippedServerSetup,
                            )
                            onComplete(
                                finalUrl,
                                finalToken,
                                darkTheme,
                                hideSleepInWeek,
                                autoReschedule,
                                modules,
                            )
                        },
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                        contentPadding = PaddingValues(vertical = 16.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(RoutineIcons.Check, contentDescription = null, modifier = Modifier.size(18.dp))
                        Text(
                            text = "Começar a usar",
                            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun OnboardingServerStep(
    serverUrl: String,
    authToken: String,
    showToken: Boolean,
    isProbing: Boolean,
    probeResult: OnboardingProbeResult?,
    onServerUrlChange: (String) -> Unit,
    onAuthTokenChange: (String) -> Unit,
    onToggleShowToken: () -> Unit,
    onTestConnection: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item(key = "welcome_hero") {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(
                    modifier = Modifier
                        .size(56.dp)
                        .clip(RoundedCornerShape(18.dp))
                        .background(cs.primaryContainer),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = RoutineIcons.today(filled = true),
                        contentDescription = null,
                        tint = cs.onPrimaryContainer,
                        modifier = Modifier.size(28.dp),
                    )
                }
                Text(
                    text = "Bem-vindo ao Linity",
                    style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.Bold),
                    color = cs.onSurface,
                )
                Text(
                    text = "Vamos deixar o app com a sua cara em menos de 1 minuto: conecte ao seu servidor, escolha só o que quiser usar e ajuste como sua agenda se comporta.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = cs.onSurfaceVariant,
                )
            }
        }

        item(key = "server_setup_card") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Servidor doméstico",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    if (probeResult != null) {
                        val dot = if (probeResult.success) ext.success else cs.error
                        val label = if (probeResult.success) {
                            "Online (${probeResult.llmProvider.ifBlank { "OK" }})"
                        } else {
                            "Falha"
                        }
                        Row(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(cs.surfaceContainerHighest)
                                .padding(horizontal = 10.dp, vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Box(modifier = Modifier.size(7.dp).clip(CircleShape).background(dot))
                            Text(
                                text = label,
                                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                                color = cs.onSurfaceVariant,
                            )
                        }
                    }
                }

                OutlinedTextField(
                    value = serverUrl,
                    onValueChange = onServerUrlChange,
                    label = { Text("URL do servidor (Tailscale ou LAN)") },
                    placeholder = { Text("http://100.x.y.z:8080") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )

                OutlinedTextField(
                    value = authToken,
                    onValueChange = onAuthTokenChange,
                    label = { Text("API Bearer Token") },
                    singleLine = true,
                    visualTransformation = if (showToken) VisualTransformation.None else PasswordVisualTransformation(),
                    trailingIcon = {
                        TextButton(onClick = onToggleShowToken) {
                            Text(if (showToken) "Ocultar" else "Ver")
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                )

                ExpressiveActionButton(
                    onClick = onTestConnection,
                    enabled = !isProbing && serverUrl.isNotBlank() && authToken.isNotBlank(),
                    containerColor = cs.secondaryContainer,
                    contentColor = cs.onSecondaryContainer,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        text = if (isProbing) "Testando conexão..." else "Testar conexão",
                        style = MaterialTheme.typography.labelLarge,
                    )
                }

                if (probeResult != null && !probeResult.success && !probeResult.errorMessage.isNullOrBlank()) {
                    Text(
                        text = probeResult.errorMessage!!,
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.error,
                    )
                } else if (probeResult?.success == true) {
                    Text(
                        text = "Conectado! Suas preferências do servidor já foram carregadas para os próximos passos.",
                        style = MaterialTheme.typography.bodySmall,
                        color = ext.success,
                    )
                }
            }
        }
    }
}

@Composable
private fun OnboardingModulesStep(
    modules: FeatureModules,
    onToggleModule: (AppModule, Boolean) -> Unit,
    onEnableAll: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(key = "modules_header") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = "Escolha suas funções",
                    style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.Bold),
                    color = cs.onSurface,
                )
                Text(
                    text = "Deixe ligado só o que você quer usar. O que ficar desligado some da tela Hoje, mas pode ser reativado com 1 toque depois.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = cs.onSurfaceVariant,
                )
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "${modules.enabledCount} de ${AppModule.entries.size} funções ativas",
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                        color = cs.primary,
                    )
                    if (modules.enabledCount < AppModule.entries.size) {
                        TextButton(onClick = onEnableAll) {
                            Text("Ativar todas", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }
            }
        }

        items(AppModule.entries, key = { it.key }) { module ->
            val enabled = modules.isEnabled(module)
            val cornerRadius by animateDpAsState(
                targetValue = if (enabled) 22.dp else 14.dp,
                animationSpec = ExpressiveSprings.fastSpatial(),
                label = "mod_radius_${module.key}",
            )
            val containerBg by animateColorAsState(
                targetValue = if (enabled) cs.surfaceContainerHigh else cs.surfaceContainerLow,
                animationSpec = ExpressiveSprings.fastEffects(),
                label = "mod_bg_${module.key}",
            )
            val borderColor by animateColorAsState(
                targetValue = if (enabled) cs.primary.copy(alpha = 0.45f) else ext.divider,
                animationSpec = ExpressiveSprings.fastEffects(),
                label = "mod_border_${module.key}",
            )
            val shape = RoundedCornerShape(cornerRadius)

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(shape)
                    .background(containerBg)
                    .border(1.dp, borderColor, shape)
                    .clickable { onToggleModule(module, !enabled) }
                    .padding(horizontal = 16.dp, vertical = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(42.dp)
                        .clip(RoundedCornerShape(RoutineRadius.MD))
                        .background(if (enabled) cs.primaryContainer else cs.surfaceContainerHighest),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = appModuleIcon(module),
                        contentDescription = null,
                        tint = if (enabled) cs.onPrimaryContainer else cs.onSurfaceVariant,
                        modifier = Modifier.size(21.dp),
                    )
                }

                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = module.titlePt,
                        style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = if (enabled) cs.onSurface else cs.onSurfaceVariant,
                    )
                    Text(
                        text = module.shortDescriptionPt,
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .background(if (enabled) cs.primary else cs.surfaceContainerHighest),
                    contentAlignment = Alignment.Center,
                ) {
                    if (enabled) {
                        Icon(
                            imageVector = RoutineIcons.Check,
                            contentDescription = "Ativa",
                            tint = cs.onPrimary,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun OnboardingStyleAndScheduleStep(
    darkTheme: Boolean,
    autoReschedule: Boolean,
    hideSleepInWeek: Boolean,
    onSelectDarkTheme: (Boolean) -> Unit,
    onToggleAutoReschedule: (Boolean) -> Unit,
    onToggleHideSleep: (Boolean) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(key = "style_header") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = "Agenda e visual",
                    style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.Bold),
                    color = cs.onSurface,
                )
                Text(
                    text = "Ajuste o tema e escolha se o Linity deve reorganizar sua agenda sozinho.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = cs.onSurfaceVariant,
                )
            }
        }

        item(key = "theme_card") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = "Tema do aplicativo",
                    style = MaterialTheme.typography.titleMedium,
                    color = cs.onSurface,
                )
                SegmentedPillTabs(
                    labels = listOf("Escuro", "Claro"),
                    selectedIndex = if (darkTheme) 0 else 1,
                    onSelect = { idx -> onSelectDarkTheme(idx == 0) },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        item(key = "schedule_prefs_card") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text(
                    text = "Comportamento da agenda",
                    style = MaterialTheme.typography.titleMedium,
                    color = cs.onSurface,
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(
                            text = "Reorganizar agenda automaticamente",
                            style = MaterialTheme.typography.bodyLarge,
                            color = cs.onSurface,
                        )
                        Text(
                            text = "Quando desligado, criar ou concluir tarefas não move os demais blocos. Você ainda pode usar Replanejar manualmente.",
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                    }
                    Switch(
                        checked = autoReschedule,
                        onCheckedChange = onToggleAutoReschedule,
                    )
                }

                HorizontalDivider(color = ext.divider)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(
                            text = "Ocultar blocos de sono",
                            style = MaterialTheme.typography.bodyLarge,
                            color = cs.onSurface,
                        )
                        Text(
                            text = "Mantém Hoje e Semana focados nas atividades do dia.",
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                    }
                    Switch(
                        checked = hideSleepInWeek,
                        onCheckedChange = onToggleHideSleep,
                    )
                }
            }
        }
    }
}

@Composable
private fun OnboardingGoogleCalendarStep(
    hasServerCreds: Boolean,
    status: GoogleCalendarStatus?,
    selectedPullIds: Set<String>,
    pushMode: GooglePushMode,
    pushTasks: Boolean,
    pushCourses: Boolean,
    pushHabits: Boolean,
    pushFixed: Boolean,
    pushSleep: Boolean,
    onConnect: () -> Unit,
    onRefreshStatus: () -> Unit,
    onTogglePullCalendar: (String) -> Unit,
    onSelectPushMode: (GooglePushMode) -> Unit,
    onTogglePushTasks: (Boolean) -> Unit,
    onTogglePushCourses: (Boolean) -> Unit,
    onTogglePushHabits: (Boolean) -> Unit,
    onTogglePushFixed: (Boolean) -> Unit,
    onTogglePushSleep: (Boolean) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(key = "gcal_header") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = "Conectar Google Agenda?",
                    style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.Bold),
                    color = cs.onSurface,
                )
                Text(
                    text = "Sincronize nos dois sentidos: seus compromissos do Google bloqueiam horários aqui e o Linity espelha sua agenda lá.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = cs.onSurfaceVariant,
                )
            }
        }

        if (!hasServerCreds) {
            item(key = "gcal_no_server") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "Disponível após conectar o servidor",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    Text(
                        text = "Como você optou por configurar o servidor depois, poderá conectar o Google Agenda a qualquer momento em Ajustes.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        } else if (status != null && !status.configuredOnServer) {
            item(key = "gcal_unconfigured_server") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "Credenciais do Google ainda não ativadas no servidor",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    Text(
                        text = "Para usar esta integração, preencha GOOGLE_CLIENT_ID e GOOGLE_CLIENT_SECRET no .env do servidor. Você pode conectar depois em Ajustes.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        } else if (status == null || !status.connected) {
            item(key = "gcal_connect_card") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(44.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(cs.primaryContainer),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = RoutineIcons.week(filled = true),
                                contentDescription = null,
                                tint = cs.onPrimaryContainer,
                                modifier = Modifier.size(22.dp),
                            )
                        }
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Sincronização bidirecional",
                                style = MaterialTheme.typography.titleMedium,
                                color = cs.onSurface,
                            )
                            Text(
                                text = "Escolha quais calendários puxar e se separa seus projetos por calendário.",
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                        }
                    }

                    ExpressiveActionButton(
                        onClick = onConnect,
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                        contentPadding = PaddingValues(vertical = 14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = "Conectar Google Agenda",
                            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        )
                    }

                    TextButton(
                        onClick = onRefreshStatus,
                        modifier = Modifier.align(Alignment.End),
                    ) {
                        Text("Já autorizei no navegador · Verificar", style = MaterialTheme.typography.labelMedium)
                    }
                }
            }
        } else {
            item(key = "gcal_connected_badge") {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.LG))
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(10.dp)
                            .clip(CircleShape)
                            .background(ext.success),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Conectado ao Google Agenda",
                            style = MaterialTheme.typography.labelLarge,
                            color = cs.onSurface,
                        )
                        Text(
                            text = status.accountEmail ?: "Conta conectada",
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }

            val pullable = status.calendars.pullableCalendars()
            if (pullable.isNotEmpty()) {
                item(key = "gcal_pull_list") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                            .padding(18.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = "Quais calendários puxar?",
                            style = MaterialTheme.typography.titleSmall,
                            color = cs.onSurface,
                        )
                        Text(
                            text = "Eventos com horário entram como blocos fixos travados (eventos de dia inteiro são ignorados).",
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                        pullable.forEach { cal ->
                            val checked = cal.calendarId in selectedPullIds
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .clickable { onTogglePullCalendar(cal.calendarId) }
                                    .padding(vertical = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Checkbox(
                                    checked = checked,
                                    onCheckedChange = { onTogglePullCalendar(cal.calendarId) },
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = cal.summary,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = cs.onSurface,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    val roleHint = if (cal.accessRole == "owner" || cal.accessRole == "writer") {
                                        if (cal.isPrimary) "Principal · edição nos dois lados" else "Edição nos dois lados"
                                    } else {
                                        "Somente leitura"
                                    }
                                    Text(
                                        text = roleHint,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = cs.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }
            }

            item(key = "gcal_push_mode") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        text = "Como separar seus projetos no Google?",
                        style = MaterialTheme.typography.titleSmall,
                        color = cs.onSurface,
                    )
                    SegmentedPillTabs(
                        labels = listOf("Calendário único", "Por projeto"),
                        selectedIndex = if (pushMode == GooglePushMode.PER_PROJECT) 1 else 0,
                        onSelect = { idx ->
                            onSelectPushMode(
                                if (idx == 1) GooglePushMode.PER_PROJECT else GooglePushMode.SINGLE_CALENDAR,
                            )
                        },
                    )
                    Text(
                        text = if (pushMode == GooglePushMode.PER_PROJECT) {
                            "Cada projeto ganha um calendário próprio (\"Linity · Projeto\") — você também pode mapear manualmente em Ajustes."
                        } else {
                            "Todos os blocos vão para um único calendário \"Linity\", diferenciados por cor."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )

                    HorizontalDivider(color = ext.divider)
                    Text(
                        text = "O que enviar para o Google",
                        style = MaterialTheme.typography.labelLarge,
                        color = cs.onSurface,
                    )
                    OnboardingMiniToggle("Tarefas de projetos", pushTasks, onTogglePushTasks)
                    OnboardingMiniToggle("Aulas", pushCourses, onTogglePushCourses)
                    OnboardingMiniToggle("Hábitos", pushHabits, onTogglePushHabits)
                    OnboardingMiniToggle("Compromissos e Trabalho", pushFixed, onTogglePushFixed)
                    OnboardingMiniToggle("Sono", pushSleep, onTogglePushSleep)
                }
            }
        }
    }
}

@Composable
private fun OnboardingMiniToggle(
    label: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = label, style = MaterialTheme.typography.bodyMedium, color = cs.onSurface)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun OnboardingFinishStep(
    serverConnected: Boolean,
    hasServerCreds: Boolean,
    modules: FeatureModules,
    autoReschedule: Boolean,
    darkTheme: Boolean,
    googleCalendarEmail: String?,
    localNotificationUiState: LocalNotificationUiState?,
    onToggleLocalNotifications: (Boolean) -> Unit,
    onOpenNotificationSettings: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(key = "finish_header") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = "Tudo pronto!",
                    style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.Bold),
                    color = cs.onSurface,
                )
                Text(
                    text = "Ative os lembretes locais neste aparelho (opcional) e revise seu resumo antes de começar.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = cs.onSurfaceVariant,
                )
            }
        }

        if (localNotificationUiState != null) {
            item(key = "onboarding_local_notif_card") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        text = "Notificações Locais",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Ativar lembretes neste aparelho",
                                style = MaterialTheme.typography.bodyLarge,
                                color = cs.onSurface,
                            )
                            Text(
                                text = "Lembretes de blocos, briefing matinal e água direto no Android — sem precisar instalar nenhum outro app.",
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                        }
                        Switch(
                            checked = localNotificationUiState.prefs.enabled,
                            onCheckedChange = onToggleLocalNotifications,
                        )
                    }

                    if (
                        shouldShowBlockedNotificationBanner(
                            hasNotificationPermission = localNotificationUiState.hasNotificationPermission,
                            permanentlyDenied = localNotificationUiState.notificationPermissionPermanentlyDenied,
                            notificationsEnabled = localNotificationUiState.prefs.enabled,
                        )
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "Permissão de notificações bloqueada no Android.",
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.error,
                                modifier = Modifier.weight(1f),
                            )
                            TextButton(onClick = onOpenNotificationSettings) {
                                Text("Abrir ajustes")
                            }
                        }
                    }
                }
            }
        }

        item(key = "onboarding_summary_card") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Resumo das configurações",
                    style = MaterialTheme.typography.titleMedium,
                    color = cs.onSurface,
                )
                SummaryRow(
                    label = "Servidor",
                    value = when {
                        serverConnected -> "Conectado"
                        hasServerCreds -> "Pronto para conectar"
                        else -> "Configurar depois"
                    },
                )
                HorizontalDivider(color = ext.divider)
                SummaryRow(
                    label = "Funções ativas",
                    value = "${modules.enabledCount} de ${AppModule.entries.size}",
                )
                HorizontalDivider(color = ext.divider)
                SummaryRow(
                    label = "Auto-reorganizar",
                    value = if (autoReschedule) "Ativada" else "Manual",
                )
                HorizontalDivider(color = ext.divider)
                SummaryRow(
                    label = "Google Agenda",
                    value = googleCalendarEmail ?: "Configurar depois",
                )
                HorizontalDivider(color = ext.divider)
                SummaryRow(
                    label = "Tema",
                    value = if (darkTheme) "Escuro" else "Claro",
                )
            }
        }

        item(key = "bottom_spacer") {
            Spacer(Modifier.height(8.dp))
        }
    }
}

@Composable
private fun SummaryRow(label: String, value: String) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = label, style = MaterialTheme.typography.bodyMedium, color = cs.onSurfaceVariant)
        Text(
            text = value,
            style = MaterialTheme.typography.labelLarge.tabularMono(ext.monoFont),
            color = cs.onSurface,
        )
    }
}
