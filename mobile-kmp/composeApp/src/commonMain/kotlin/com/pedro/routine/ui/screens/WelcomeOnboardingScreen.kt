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
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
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
import com.pedro.routine.model.OnboardingProbeResult
import com.pedro.routine.model.resolveOnboardingSubmitCredentials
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
    onDismiss: () -> Unit,
    onPreviewDarkTheme: (Boolean) -> Unit,
    onProbeConnection: suspend (serverUrl: String, authToken: String) -> OnboardingProbeResult,
    onComplete: (
        serverUrl: String,
        authToken: String,
        darkTheme: Boolean,
        hideSleepInWeek: Boolean,
        autoRescheduleEnabled: Boolean,
        modules: FeatureModules,
    ) -> Unit,
    pushUiState: UnifiedPushUiState? = null,
    onToggleUnifiedPush: (Boolean) -> Unit = {},
    onOpenNotificationSettings: () -> Unit = {},
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val scope = rememberCoroutineScope()

    var step by remember { mutableIntStateOf(0) }
    var serverUrl by remember { mutableStateOf(state.config.serverUrl) }
    var authToken by remember { mutableStateOf(state.config.authToken) }
    var showToken by remember { mutableStateOf(false) }

    var isProbing by remember { mutableStateOf(false) }
    var probeResult by remember { mutableStateOf<OnboardingProbeResult?>(null) }
    var lastProbedKey by remember { mutableStateOf<String?>(null) }
    var skippedServerSetup by remember { mutableStateOf(false) }

    var modules by remember { mutableStateOf(state.effectiveModules) }
    var darkTheme by remember { mutableStateOf(state.config.darkTheme) }
    var autoReschedule by remember { mutableStateOf(state.effectiveAutoReschedule) }
    var hideSleepInWeek by remember { mutableStateOf(state.config.hideSleepInWeek) }
    var userEditedPreferences by remember { mutableStateOf(false) }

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
                        text = "${step + 1} / 4",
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
                repeat(4) { idx ->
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

                else -> OnboardingFinishStep(
                    serverConnected = !skippedServerSetup && probeResult?.success == true,
                    hasServerCreds = !skippedServerSetup && serverUrl.isNotBlank() && authToken.isNotBlank(),
                    modules = modules,
                    autoReschedule = autoReschedule,
                    darkTheme = darkTheme,
                    pushUiState = pushUiState,
                    onToggleUnifiedPush = onToggleUnifiedPush,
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
                        onClick = { step = (step + 1).coerceAtMost(3) },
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
private fun OnboardingFinishStep(
    serverConnected: Boolean,
    hasServerCreds: Boolean,
    modules: FeatureModules,
    autoReschedule: Boolean,
    darkTheme: Boolean,
    pushUiState: UnifiedPushUiState?,
    onToggleUnifiedPush: (Boolean) -> Unit,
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
                    text = "Ative os lembretes push (opcional) e revise seu resumo antes de começar.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = cs.onSurfaceVariant,
                )
            }
        }

        if (pushUiState != null) {
            item(key = "onboarding_push_card") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        text = "Notificações Push",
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
                                text = "Receber lembretes via UnifiedPush",
                                style = MaterialTheme.typography.bodyLarge,
                                color = cs.onSurface,
                            )
                            Text(
                                text = if (pushUiState.distributor != null) {
                                    "Distribuidor detectado: ${pushUiState.distributor}"
                                } else {
                                    "Usa o app ntfy em segundo plano para alertas nativos."
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                        }
                        Switch(
                            checked = pushUiState.enabled,
                            onCheckedChange = onToggleUnifiedPush,
                        )
                    }

                    if (!pushUiState.hasNotificationPermission) {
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
