package com.pedro.routine.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.AppModule
import com.pedro.routine.state.ConnectionStatus
import com.pedro.routine.state.RoutineAppConfig
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.components.appModuleIcon
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.SegmentedPillTabs
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono

data class UnifiedPushUiState(
    val enabled: Boolean = false,
    val hasNotificationPermission: Boolean = true,
    val distributor: String? = null,
    val endpoint: String? = null,
    val syncedWithCurrentServer: Boolean = false,
    val statusMessage: String? = null,
    val errorMessage: String? = null,
    val isTesting: Boolean = false,
)

@Composable
fun SettingsScreen(
    state: RoutineUiState,
    onBack: () -> Unit,
    onSaveConfig: (RoutineAppConfig) -> Unit,
    onSetDarkTheme: (Boolean) -> Unit,
    onToggleHideSleep: () -> Unit,
    onSetAutoReschedule: (Boolean) -> Unit = {},
    onToggleModule: (AppModule, Boolean) -> Unit = { _, _ -> },
    onReopenOnboarding: () -> Unit = {},
    pushUiState: UnifiedPushUiState? = null,
    onToggleUnifiedPush: (Boolean) -> Unit = {},
    onSendTestPush: () -> Unit = {},
    onOpenNotificationSettings: () -> Unit = {},
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    var url by remember(state.config.serverUrl) { mutableStateOf(state.config.serverUrl) }
    var token by remember(state.config.authToken) { mutableStateOf(state.config.authToken) }
    var showToken by remember { mutableStateOf(false) }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding()
            .imePadding(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 36.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item(key = "settings_header") {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                TactileCircleIconButton(
                    icon = RoutineIcons.Back,
                    contentDescription = "Voltar",
                    onClick = onBack,
                )
                Text(
                    text = "Ajustes",
                    style = MaterialTheme.typography.headlineSmall,
                    color = cs.onSurface,
                )
            }
        }

        // Server connection card
        item(key = "server_card") {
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
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(cs.surfaceContainerHighest)
                            .padding(horizontal = 10.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        val dot = when (state.connectionStatus) {
                            ConnectionStatus.ONLINE -> ext.success
                            ConnectionStatus.CONNECTING -> cs.tertiary
                            ConnectionStatus.OFFLINE -> cs.error
                            ConnectionStatus.UNCONFIGURED -> cs.outline
                        }
                        Box(modifier = Modifier.size(7.dp).clip(CircleShape).background(dot))
                        Text(
                            text = when (state.connectionStatus) {
                                ConnectionStatus.ONLINE -> "Online (${state.llmProvider.ifBlank { "OK" }})"
                                ConnectionStatus.CONNECTING -> "Conectando"
                                ConnectionStatus.OFFLINE -> "Offline"
                                ConnectionStatus.UNCONFIGURED -> "Não configurado"
                            },
                            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                            color = cs.onSurfaceVariant,
                        )
                    }
                }

                OutlinedTextField(
                    value = url,
                    onValueChange = { url = it },
                    label = { Text("URL do servidor (Tailscale ou LAN)") },
                    placeholder = { Text("http://100.x.y.z:8080") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )

                OutlinedTextField(
                    value = token,
                    onValueChange = { token = it },
                    label = { Text("API Bearer Token") },
                    singleLine = true,
                    visualTransformation = if (showToken) VisualTransformation.None else PasswordVisualTransformation(),
                    trailingIcon = {
                        TextButton(onClick = { showToken = !showToken }) {
                            Text(if (showToken) "Ocultar" else "Ver")
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                )

                ExpressiveActionButton(
                    onClick = {
                        onSaveConfig(
                            state.config.copy(
                                serverUrl = url.trim(),
                                authToken = token.trim(),
                            ),
                        )
                    },
                    containerColor = cs.primary,
                    contentColor = cs.onPrimary,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("Salvar e testar conexão", style = MaterialTheme.typography.labelLarge)
                }
            }
        }

        // Appearance & Calendar preferences
        item(key = "prefs_card") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text(
                    text = "Aparência e agenda",
                    style = MaterialTheme.typography.titleMedium,
                    color = cs.onSurface,
                )

                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Tema do aplicativo", style = MaterialTheme.typography.bodyLarge, color = cs.onSurface)
                    SegmentedPillTabs(
                        labels = listOf("Escuro", "Claro"),
                        selectedIndex = if (state.config.darkTheme) 0 else 1,
                        onSelect = { idx -> onSetDarkTheme(idx == 0) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                HorizontalDivider(color = ext.divider)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            "Reorganizar agenda automaticamente",
                            style = MaterialTheme.typography.bodyLarge,
                            color = cs.onSurface,
                        )
                        Text(
                            "Quando desativado, sua agenda só muda quando você tocar em Replanejar",
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                    }
                    Switch(
                        checked = state.effectiveAutoReschedule,
                        onCheckedChange = onSetAutoReschedule,
                    )
                }

                HorizontalDivider(color = ext.divider)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Ocultar blocos de sono", style = MaterialTheme.typography.bodyLarge, color = cs.onSurface)
                        Text(
                            "Mantém Hoje e Semana focados em aulas, trabalho, tarefas e hábitos",
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                    }
                    Switch(
                        checked = state.config.hideSleepInWeek,
                        onCheckedChange = { onToggleHideSleep() },
                    )
                }
            }
        }

        // Feature modules toggles card
        item(key = "modules_card") {
            val modules = state.effectiveModules
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    Text(
                        text = "Funções do app",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    Text(
                        text = "Funções desativadas somem da tela Hoje e pedem confirmação para reativar ao abrir.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }

                AppModule.entries.forEachIndexed { idx, module ->
                    if (idx > 0) {
                        HorizontalDivider(color = ext.divider)
                    }
                    val enabled = modules.isEnabled(module)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(RoundedCornerShape(RoutineRadius.MD))
                                .background(if (enabled) cs.primaryContainer else cs.surfaceContainerHighest),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = appModuleIcon(module),
                                contentDescription = null,
                                tint = if (enabled) cs.onPrimaryContainer else cs.onSurfaceVariant,
                                modifier = Modifier.size(19.dp),
                            )
                        }
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = module.titlePt,
                                style = MaterialTheme.typography.bodyLarge,
                                color = cs.onSurface,
                            )
                            Text(
                                text = module.shortDescriptionPt,
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                        }
                        Switch(
                            checked = enabled,
                            onCheckedChange = { onToggleModule(module, it) },
                        )
                    }
                }
            }
        }

        if (pushUiState != null) {
            item(key = "unifiedpush_card") {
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
                            text = "Notificações Push",
                            style = MaterialTheme.typography.titleMedium,
                            color = cs.onSurface,
                        )
                        val (dotColor, badgeText) = when {
                            pushUiState.enabled && pushUiState.syncedWithCurrentServer && pushUiState.hasNotificationPermission ->
                                ext.success to "UnifiedPush ativo"
                            pushUiState.enabled && !pushUiState.hasNotificationPermission ->
                                cs.error to "Sem permissão"
                            pushUiState.enabled ->
                                cs.tertiary to "Sincronizando"
                            pushUiState.distributor == null ->
                                cs.outline to "Sem distribuidor"
                            else ->
                                cs.outline to "Desativado"
                        }
                        Row(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(cs.surfaceContainerHighest)
                                .padding(horizontal = 10.dp, vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Box(modifier = Modifier.size(7.dp).clip(CircleShape).background(dotColor))
                            Text(
                                text = badgeText,
                                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                                color = cs.onSurfaceVariant,
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                "Receber lembretes via UnifiedPush",
                                style = MaterialTheme.typography.bodyLarge,
                                color = cs.onSurface,
                            )
                            Text(
                                "Usa o app ntfy (ou outro distribuidor UnifiedPush) em segundo plano para exibir alertas nativos do Linity",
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
                                text = "Permissão de notificações do Android está bloqueada.",
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.error,
                                modifier = Modifier.weight(1f),
                            )
                            TextButton(onClick = onOpenNotificationSettings) {
                                Text("Abrir ajustes")
                            }
                        }
                    }

                    if (pushUiState.distributor != null) {
                        Text(
                            text = "Distribuidor: ${pushUiState.distributor}",
                            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                            color = cs.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    } else {
                        Text(
                            text = "Instale o app ntfy (Google Play / F-Droid) e conecte ao seu servidor ntfy antes de ativar.",
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                    }

                    pushUiState.endpoint?.let { ep ->
                        Text(
                            text = "Endpoint: $ep",
                            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                            color = cs.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }

                    pushUiState.statusMessage?.let { msg ->
                        Text(
                            text = msg,
                            style = MaterialTheme.typography.bodySmall,
                            color = ext.success,
                        )
                    }

                    pushUiState.errorMessage?.let { err ->
                        Text(
                            text = err,
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.error,
                        )
                    }

                    if (pushUiState.enabled && pushUiState.endpoint != null) {
                        ExpressiveActionButton(
                            onClick = onSendTestPush,
                            enabled = !pushUiState.isTesting,
                            containerColor = cs.secondaryContainer,
                            contentColor = cs.onSecondaryContainer,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                if (pushUiState.isTesting) "Enviando teste..." else "Enviar notificação de teste",
                                style = MaterialTheme.typography.labelLarge,
                            )
                        }
                    }
                }
            }
        }

        // Reopen Welcome / Onboarding assistant card
        item(key = "onboarding_reopen_card") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Configuração inicial",
                    style = MaterialTheme.typography.titleMedium,
                    color = cs.onSurface,
                )
                Text(
                    text = "Quer rever passo a passo a conexão, os módulos ativos e o estilo do app?",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                )
                ExpressiveActionButton(
                    onClick = onReopenOnboarding,
                    containerColor = cs.surfaceContainerHighest,
                    contentColor = cs.onSurface,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("Reabrir tela de boas-vindas", style = MaterialTheme.typography.labelLarge)
                }
            }
        }
    }
}
