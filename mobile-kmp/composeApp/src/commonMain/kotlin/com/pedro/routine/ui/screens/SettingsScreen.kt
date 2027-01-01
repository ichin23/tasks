package com.pedro.routine.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.AppModule
import com.pedro.routine.model.GoogleCalendarStatus
import com.pedro.routine.model.GooglePushMode
import com.pedro.routine.model.Project
import com.pedro.routine.model.ProjectCalendarAssignment
import com.pedro.routine.model.ProjectStatus
import com.pedro.routine.model.UpdateGoogleCalendarSettingsRequest
import com.pedro.routine.model.pullableCalendars
import com.pedro.routine.model.writableCalendars
import com.pedro.routine.notifications.LocalNotificationPrefs
import com.pedro.routine.notifications.isValidHhMm
import com.pedro.routine.notifications.shouldShowBlockedNotificationBanner
import com.pedro.routine.state.ConnectionStatus
import kotlinx.datetime.Instant
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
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

data class LocalNotificationUiState(
    val prefs: LocalNotificationPrefs = LocalNotificationPrefs(),
    val hasNotificationPermission: Boolean = true,
    val notificationPermissionPermanentlyDenied: Boolean = false,
    val canScheduleExactAlarms: Boolean = true,
    val scheduledCount: Int = 0,
    val nextHydrationReminderEpochMs: Long? = null,
    val lastSyncEpochMs: Long? = null,
    val isSyncing: Boolean = false,
    val statusMessage: String? = null,
    val errorMessage: String? = null,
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
    onToggleHydrationReminders: (Boolean) -> Unit = {},
    onReopenOnboarding: () -> Unit = {},
    onConnectGoogleCalendar: () -> Unit = {},
    onRefreshGoogleCalendars: () -> Unit = {},
    onSyncGoogleCalendar: () -> Unit = {},
    onUpdateGoogleCalendarSettings: (UpdateGoogleCalendarSettingsRequest) -> Unit = {},
    onDisconnectGoogleCalendar: (deletePushedEvents: Boolean, removePulledBlocks: Boolean) -> Unit = { _, _ -> },
    localNotificationUiState: LocalNotificationUiState? = null,
    onToggleLocalNotifications: (Boolean) -> Unit = {},
    onUpdateLocalNotificationPrefs: ((LocalNotificationPrefs) -> LocalNotificationPrefs) -> Unit = {},
    onSendTestNotification: () -> Unit = {},
    onSyncNotificationsNow: () -> Unit = {},
    onOpenNotificationSettings: () -> Unit = {},
    onOpenExactAlarmSettings: () -> Unit = {},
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

        if (localNotificationUiState != null) {
            item(key = "local_notifications_card") {
                LocalNotificationSettingsCard(
                    uiState = localNotificationUiState,
                    hydrationModuleEnabled = state.effectiveModules.hydration,
                    hydrationRemindersEnabled = state.hydration?.settings?.enabled ?: true,
                    hydrationIntervalMinutes = state.hydration?.settings?.reminderIntervalMinutes ?: 90,
                    onToggleMaster = onToggleLocalNotifications,
                    onUpdatePrefs = onUpdateLocalNotificationPrefs,
                    onToggleHydrationReminders = onToggleHydrationReminders,
                    onSendTest = onSendTestNotification,
                    onSyncNow = onSyncNotificationsNow,
                    onOpenNotificationSettings = onOpenNotificationSettings,
                    onOpenExactAlarmSettings = onOpenExactAlarmSettings,
                )
            }
        }

        // Google Calendar Bidirectional Sync card
        item(key = "google_calendar_card") {
            GoogleCalendarSettingsCard(
                status = state.googleCalendarStatus,
                isSyncing = state.isSyncingGoogleCalendar,
                projects = state.overview?.projects.orEmpty().filter { it.status == ProjectStatus.ACTIVE },
                isServerConfigured = state.config.isConfigured,
                onConnect = onConnectGoogleCalendar,
                onRefreshCalendars = onRefreshGoogleCalendars,
                onSyncNow = onSyncGoogleCalendar,
                onUpdateSettings = onUpdateGoogleCalendarSettings,
                onDisconnect = onDisconnectGoogleCalendar,
            )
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

@Composable
private fun GoogleCalendarSettingsCard(
    status: GoogleCalendarStatus?,
    isSyncing: Boolean,
    projects: List<Project>,
    isServerConfigured: Boolean,
    onConnect: () -> Unit,
    onRefreshCalendars: () -> Unit,
    onSyncNow: () -> Unit,
    onUpdateSettings: (UpdateGoogleCalendarSettingsRequest) -> Unit,
    onDisconnect: (deletePushedEvents: Boolean, removePulledBlocks: Boolean) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    var showDisconnectDialog by remember { mutableStateOf(false) }
    var deletePushedOnDisconnect by remember { mutableStateOf(false) }
    var removePulledOnDisconnect by remember { mutableStateOf(false) }
    var showDefaultCalMenu by remember { mutableStateOf(false) }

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
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = "Google Agenda",
                    style = MaterialTheme.typography.titleMedium,
                    color = cs.onSurface,
                )
                Text(
                    text = when {
                        !isServerConfigured -> "Conecte o servidor primeiro"
                        status == null -> "Verificando status..."
                        !status.configuredOnServer -> "Credenciais OAuth não configuradas no servidor"
                        status.connected -> status.accountEmail ?: "Conectado"
                        else -> "Desconectado · sync nos dois sentidos"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (status?.connected == true) {
                Box(
                    modifier = Modifier
                        .size(10.dp)
                        .clip(CircleShape)
                        .background(if (status.lastSyncError != null) cs.error else ext.success),
                )
            }
        }

        if (status?.lastSyncError != null) {
            Text(
                text = status.lastSyncError!!,
                style = MaterialTheme.typography.bodySmall,
                color = cs.error,
            )
        }

        if (!isServerConfigured) {
            Text(
                text = "Salve a URL e o token do servidor acima para habilitar a sincronização com o Google Agenda.",
                style = MaterialTheme.typography.bodySmall,
                color = cs.onSurfaceVariant,
            )
        } else if (status != null && !status.configuredOnServer) {
            Text(
                text = "Preencha GOOGLE_CLIENT_ID e GOOGLE_CLIENT_SECRET no .env do servidor (veja a seção 9 de deployment-home-server.md).",
                style = MaterialTheme.typography.bodySmall,
                color = cs.onSurfaceVariant,
            )
        } else if (status == null || !status.connected) {
            ExpressiveActionButton(
                onClick = onConnect,
                containerColor = cs.primary,
                contentColor = cs.onPrimary,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    "Conectar Google Agenda",
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                )
            }
        } else {
            val s = status.settings
            val pullable = status.calendars.pullableCalendars()
            val writable = status.calendars.writableCalendars()

            status.lastSyncAt?.let { ts ->
                Text(
                    text = "Última sincronização: $ts",
                    style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                    color = cs.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                ExpressiveActionButton(
                    onClick = onSyncNow,
                    enabled = !isSyncing,
                    containerColor = cs.primary,
                    contentColor = cs.onPrimary,
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(RoutineIcons.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                    Text(
                        if (isSyncing) "Sincronizando..." else "Sincronizar agora",
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
                OutlinedButton(
                    onClick = onRefreshCalendars,
                    enabled = !isSyncing,
                ) {
                    Text("Calendários", style = MaterialTheme.typography.labelMedium)
                }
            }

            HorizontalDivider(color = ext.divider)

            // Pull toggle + pullable calendars
            SettingsToggleRow(
                title = "Puxar do Google → Linity",
                subtitle = "Eventos com horário viram blocos fixos travados",
                checked = s.pullEnabled,
                onCheckedChange = { enabled ->
                    onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pullEnabled = enabled))
                },
            )

            if (s.pullEnabled && pullable.isNotEmpty()) {
                var optimisticPullIds by remember(status.calendars) {
                    mutableStateOf(pullable.filter { it.pullEnabled }.map { it.calendarId }.toSet())
                }
                fun togglePullCalendar(calendarId: String, want: Boolean) {
                    val next = if (want) optimisticPullIds + calendarId else optimisticPullIds - calendarId
                    optimisticPullIds = next
                    onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pullCalendarIds = next.toList()))
                }
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        text = "Calendários puxados",
                        style = MaterialTheme.typography.labelLarge,
                        color = cs.onSurfaceVariant,
                    )
                    pullable.forEach { cal ->
                        val checked = cal.calendarId in optimisticPullIds
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .clickable { togglePullCalendar(cal.calendarId, !checked) }
                                .padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(10.dp)
                                    .clip(CircleShape)
                                    .background(parseHexColorOrDefault(cal.backgroundColor, cs.primary)),
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = cal.summary,
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = cs.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = if (cal.accessRole == "owner" || cal.accessRole == "writer") {
                                        "Edição nos dois lados"
                                    } else {
                                        "Somente leitura"
                                    },
                                    style = MaterialTheme.typography.labelSmall,
                                    color = cs.onSurfaceVariant,
                                )
                            }
                            Switch(
                                checked = checked,
                                onCheckedChange = { want -> togglePullCalendar(cal.calendarId, want) },
                            )
                        }
                    }
                }
            }

            HorizontalDivider(color = ext.divider)

            // Push toggle + project separation mode
            SettingsToggleRow(
                title = "Enviar do Linity → Google",
                subtitle = "Espelha sua agenda planejada no Google Agenda",
                checked = s.pushEnabled,
                onCheckedChange = { enabled ->
                    onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pushEnabled = enabled))
                },
            )

            if (s.pushEnabled) {
                Text(
                    text = "Separação de projetos",
                    style = MaterialTheme.typography.labelLarge,
                    color = cs.onSurfaceVariant,
                )
                SegmentedPillTabs(
                    labels = listOf("Calendário único", "Por projeto"),
                    selectedIndex = if (s.pushMode == GooglePushMode.PER_PROJECT) 1 else 0,
                    onSelect = { idx ->
                        val nextMode = if (idx == 1) GooglePushMode.PER_PROJECT else GooglePushMode.SINGLE_CALENDAR
                        if (nextMode != s.pushMode) {
                            onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pushMode = nextMode))
                        }
                    },
                )

                // Default destination calendar picker
                val defaultCalLabel = s.defaultPushCalendarId?.let { id ->
                    status.calendars.firstOrNull { it.calendarId == id }?.summary
                } ?: "Linity (automático)"
                Box {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .clickable { showDefaultCalMenu = true }
                            .padding(vertical = 8.dp, horizontal = 4.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Calendário padrão do Linity",
                                style = MaterialTheme.typography.bodyMedium,
                                color = cs.onSurface,
                            )
                            Text(
                                text = defaultCalLabel,
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.primary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Text("Alterar", style = MaterialTheme.typography.labelMedium, color = cs.primary)
                    }
                    DropdownMenu(
                        expanded = showDefaultCalMenu,
                        onDismissRequest = { showDefaultCalMenu = false },
                    ) {
                        DropdownMenuItem(
                            text = { Text("Linity (criar/usar automático)") },
                            onClick = {
                                showDefaultCalMenu = false
                                onUpdateSettings(
                                    UpdateGoogleCalendarSettingsRequest(
                                        updateDefaultPushCalendar = true,
                                        defaultPushCalendarId = null,
                                    ),
                                )
                            },
                        )
                        writable.forEach { cal ->
                            DropdownMenuItem(
                                text = { Text(cal.summary) },
                                onClick = {
                                    showDefaultCalMenu = false
                                    onUpdateSettings(
                                        UpdateGoogleCalendarSettingsRequest(
                                            updateDefaultPushCalendar = true,
                                            defaultPushCalendarId = cal.calendarId,
                                        ),
                                    )
                                },
                            )
                        }
                    }
                }

                // Per-project explicit calendar mapping overrides
                if (projects.isNotEmpty()) {
                    val mapsByProject = remember(status.projectMaps) {
                        status.projectMaps.associateBy { it.projectId }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(
                            text = "Mapeamento por projeto",
                            style = MaterialTheme.typography.labelLarge,
                            color = cs.onSurfaceVariant,
                        )
                        projects.forEach { project ->
                            var expanded by remember(project.id) { mutableStateOf(false) }
                            val mapping = mapsByProject[project.id]
                            val mappedLabel = when {
                                mapping == null || !mapping.isExplicitOverride -> {
                                    if (s.pushMode == GooglePushMode.PER_PROJECT) {
                                        "Automático (Linity · ${project.name})"
                                    } else {
                                        "Padrão ($defaultCalLabel)"
                                    }
                                }
                                else -> status.calendars
                                    .firstOrNull { it.calendarId == mapping.googleCalendarId }
                                    ?.summary
                                    ?: "Calendário vinculado"
                            }
                            Box {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .clickable { expanded = true }
                                        .padding(vertical = 6.dp, horizontal = 4.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = project.name,
                                            style = MaterialTheme.typography.bodyMedium,
                                            color = cs.onSurface,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = mappedLabel,
                                            style = MaterialTheme.typography.labelSmall,
                                            color = cs.onSurfaceVariant,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    Text("Escolher", style = MaterialTheme.typography.labelSmall, color = cs.primary)
                                }
                                DropdownMenu(
                                    expanded = expanded,
                                    onDismissRequest = { expanded = false },
                                ) {
                                    DropdownMenuItem(
                                        text = { Text("Seguir modo padrão") },
                                        onClick = {
                                            expanded = false
                                            onUpdateSettings(
                                                UpdateGoogleCalendarSettingsRequest(
                                                    projectMaps = listOf(
                                                        ProjectCalendarAssignment(project.id, null),
                                                    ),
                                                ),
                                            )
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Calendário próprio (Linity · ${project.name})") },
                                        onClick = {
                                            expanded = false
                                            onUpdateSettings(
                                                UpdateGoogleCalendarSettingsRequest(
                                                    projectMaps = listOf(
                                                        ProjectCalendarAssignment(project.id, "__auto__"),
                                                    ),
                                                ),
                                            )
                                        },
                                    )
                                    writable.forEach { cal ->
                                        DropdownMenuItem(
                                            text = { Text(cal.summary) },
                                            onClick = {
                                                expanded = false
                                                onUpdateSettings(
                                                    UpdateGoogleCalendarSettingsRequest(
                                                        projectMaps = listOf(
                                                            ProjectCalendarAssignment(project.id, cal.calendarId),
                                                        ),
                                                    ),
                                                )
                                            },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                HorizontalDivider(color = ext.divider)
                Text(
                    text = "Tipos de blocos enviados",
                    style = MaterialTheme.typography.labelLarge,
                    color = cs.onSurfaceVariant,
                )
                SettingsToggleRow("Tarefas de projetos", null, s.pushTasks) {
                    onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pushTasks = it))
                }
                SettingsToggleRow("Aulas", null, s.pushCourses) {
                    onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pushCourses = it))
                }
                SettingsToggleRow("Hábitos", null, s.pushHabits) {
                    onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pushHabits = it))
                }
                SettingsToggleRow("Compromissos fixos e Trabalho", null, s.pushFixed) {
                    onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pushFixed = it))
                }
                SettingsToggleRow("Sono", null, s.pushSleep) {
                    onUpdateSettings(UpdateGoogleCalendarSettingsRequest(pushSleep = it))
                }
            }

            HorizontalDivider(color = ext.divider)
            TextButton(
                onClick = {
                    deletePushedOnDisconnect = false
                    removePulledOnDisconnect = false
                    showDisconnectDialog = true
                },
                modifier = Modifier.align(Alignment.End),
            ) {
                Text("Desconectar Google Agenda", color = cs.error)
            }
        }
    }

    if (showDisconnectDialog) {
        AlertDialog(
            onDismissRequest = { showDisconnectDialog = false },
            title = { Text("Desconectar Google Agenda?") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        "A sincronização será interrompida. Calendários criados no Google nunca são apagados automaticamente.",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { deletePushedOnDisconnect = !deletePushedOnDisconnect },
                    ) {
                        Checkbox(
                            checked = deletePushedOnDisconnect,
                            onCheckedChange = { deletePushedOnDisconnect = it },
                        )
                        Text(
                            "Apagar eventos enviados pelo Linity no Google",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { removePulledOnDisconnect = !removePulledOnDisconnect },
                    ) {
                        Checkbox(
                            checked = removePulledOnDisconnect,
                            onCheckedChange = { removePulledOnDisconnect = it },
                        )
                        Text(
                            "Remover blocos futuros puxados do Google aqui",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showDisconnectDialog = false
                        onDisconnect(deletePushedOnDisconnect, removePulledOnDisconnect)
                    },
                ) {
                    Text("Desconectar", color = cs.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDisconnectDialog = false }) {
                    Text("Cancelar")
                }
            },
        )
    }
}

@Composable
private fun SettingsToggleRow(
    title: String,
    subtitle: String?,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(text = title, style = MaterialTheme.typography.bodyMedium, color = cs.onSurface)
            if (!subtitle.isNullOrBlank()) {
                Text(text = subtitle, style = MaterialTheme.typography.bodySmall, color = cs.onSurfaceVariant)
            }
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

private fun parseHexColorOrDefault(hex: String?, fallback: Color): Color {
    val clean = hex?.trim()?.removePrefix("#") ?: return fallback
    return runCatching {
        when (clean.length) {
            6 -> Color(clean.toLong(16) or 0xFF000000L)
            8 -> Color(clean.toLong(16))
            else -> fallback
        }
    }.getOrDefault(fallback)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun LocalNotificationSettingsCard(
    uiState: LocalNotificationUiState,
    hydrationModuleEnabled: Boolean,
    hydrationRemindersEnabled: Boolean,
    hydrationIntervalMinutes: Int,
    onToggleMaster: (Boolean) -> Unit,
    onUpdatePrefs: ((LocalNotificationPrefs) -> LocalNotificationPrefs) -> Unit,
    onToggleHydrationReminders: (Boolean) -> Unit,
    onSendTest: () -> Unit,
    onSyncNow: () -> Unit,
    onOpenNotificationSettings: () -> Unit,
    onOpenExactAlarmSettings: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val prefs = uiState.prefs

    var editingMorningTime by remember { mutableStateOf(false) }
    var editingEveningTime by remember { mutableStateOf(false) }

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
                text = "Notificações Locais",
                style = MaterialTheme.typography.titleMedium,
                color = cs.onSurface,
            )
            val (dotColor, badgeText) = when {
                prefs.enabled && !uiState.hasNotificationPermission ->
                    cs.error to "Sem permissão"
                prefs.enabled ->
                    ext.success to "Ativo (${uiState.scheduledCount})"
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
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = "Ativar notificações neste aparelho",
                    style = MaterialTheme.typography.bodyLarge,
                    color = cs.onSurface,
                )
                Text(
                    text = "Agenda lembretes direto no Android — funciona sem app externo e até offline.",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                )
            }
            Spacer(Modifier.width(12.dp))
            Switch(
                checked = prefs.enabled,
                onCheckedChange = onToggleMaster,
            )
        }

        if (
            shouldShowBlockedNotificationBanner(
                hasNotificationPermission = uiState.hasNotificationPermission,
                permanentlyDenied = uiState.notificationPermissionPermanentlyDenied,
                notificationsEnabled = prefs.enabled,
            )
        ) {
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

        if (prefs.enabled && !uiState.canScheduleExactAlarms) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Alarmes exatos desativados — lembretes podem variar alguns minutos em modo repouso.",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = onOpenExactAlarmSettings) {
                    Text("Permitir exato")
                }
            }
        }

        if (prefs.enabled) {
            HorizontalDivider(color = ext.divider)

            // Block reminders + lead time presets
            SettingsToggleRow(
                title = "Lembretes de blocos",
                subtitle = "Avisa antes de aulas, tarefas, hábitos e compromissos.",
                checked = prefs.blockRemindersEnabled,
                onCheckedChange = { enabled ->
                    onUpdatePrefs { it.copy(blockRemindersEnabled = enabled) }
                },
            )
            if (prefs.blockRemindersEnabled) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        text = "Antecedência",
                        style = MaterialTheme.typography.labelMedium,
                        color = cs.onSurfaceVariant,
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        LocalNotificationPrefs.LEAD_MINUTE_PRESETS.forEach { mins ->
                            val selected = prefs.blockLeadMinutes == mins
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(RoutineRadius.MD))
                                    .background(if (selected) cs.primary else cs.surfaceContainerHighest)
                                    .clickable {
                                        onUpdatePrefs { it.copy(blockLeadMinutes = mins) }
                                    }
                                    .padding(horizontal = 12.dp, vertical = 7.dp),
                            ) {
                                Text(
                                    text = "$mins min",
                                    style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                                    color = if (selected) cs.onPrimary else cs.onSurface,
                                )
                            }
                        }
                    }
                }
            }

            HorizontalDivider(color = ext.divider)

            // Morning briefing + time pill
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("Briefing matinal", style = MaterialTheme.typography.bodyMedium, color = cs.onSurface)
                    Text(
                        text = "Resumo da sua agenda do dia e próximo treino.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
                if (prefs.morningBriefingEnabled) {
                    Box(
                        modifier = Modifier
                            .padding(end = 8.dp)
                            .clip(RoundedCornerShape(RoutineRadius.MD))
                            .background(cs.surfaceContainerHighest)
                            .clickable { editingMorningTime = true }
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                    ) {
                        Text(
                            text = prefs.morningBriefingTime,
                            style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                            color = cs.primary,
                        )
                    }
                }
                Switch(
                    checked = prefs.morningBriefingEnabled,
                    onCheckedChange = { enabled ->
                        onUpdatePrefs { it.copy(morningBriefingEnabled = enabled) }
                    },
                )
            }

            HorizontalDivider(color = ext.divider)

            // Evening check-in + time pill
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("Check-in noturno", style = MaterialTheme.typography.bodyMedium, color = cs.onSurface)
                    Text(
                        text = "Lembra de fechar os blocos e ajustar o dia seguinte.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
                if (prefs.eveningCheckinEnabled) {
                    Box(
                        modifier = Modifier
                            .padding(end = 8.dp)
                            .clip(RoundedCornerShape(RoutineRadius.MD))
                            .background(cs.surfaceContainerHighest)
                            .clickable { editingEveningTime = true }
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                    ) {
                        Text(
                            text = prefs.eveningCheckinTime,
                            style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                            color = cs.primary,
                        )
                    }
                }
                Switch(
                    checked = prefs.eveningCheckinEnabled,
                    onCheckedChange = { enabled ->
                        onUpdatePrefs { it.copy(eveningCheckinEnabled = enabled) }
                    },
                )
            }

            HorizontalDivider(color = ext.divider)

            // Hydration reminders (single source of truth: hydration.settings.enabled)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("Lembretes de hidratação", style = MaterialTheme.typography.bodyMedium, color = cs.onSurface)
                    Text(
                        text = if (hydrationModuleEnabled) {
                            "A cada $hydrationIntervalMinutes min na janela ativa (sincronizado com a tela de Hidratação)."
                        } else {
                            "Módulo Hidratação desativado em Funções do app."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
                Spacer(Modifier.width(12.dp))
                Switch(
                    checked = hydrationModuleEnabled && hydrationRemindersEnabled,
                    enabled = hydrationModuleEnabled,
                    onCheckedChange = onToggleHydrationReminders,
                )
            }

            HorizontalDivider(color = ext.divider)

            val syncLabel = uiState.lastSyncEpochMs?.let { formatEpochMsLocalHhMm(it) }
            Text(
                text = buildString {
                    append("${uiState.scheduledCount} alertas agendados nas próximas 36h")
                    if (syncLabel != null) {
                        append(" · Último sync: $syncLabel")
                    }
                },
                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                color = cs.onSurfaceVariant,
            )
        }

        uiState.statusMessage?.let { msg ->
            Text(
                text = msg,
                style = MaterialTheme.typography.bodySmall,
                color = ext.success,
            )
        }

        uiState.errorMessage?.let { err ->
            Text(
                text = err,
                style = MaterialTheme.typography.bodySmall,
                color = cs.error,
            )
        }

        if (prefs.enabled) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                ExpressiveActionButton(
                    onClick = onSendTest,
                    containerColor = cs.secondaryContainer,
                    contentColor = cs.onSecondaryContainer,
                    modifier = Modifier.weight(1f),
                ) {
                    Text("Testar notificação", style = MaterialTheme.typography.labelLarge)
                }
                OutlinedButton(
                    onClick = onSyncNow,
                    enabled = !uiState.isSyncing,
                    modifier = Modifier.weight(1f),
                ) {
                    Text(if (uiState.isSyncing) "Sincronizando..." else "Sincronizar agora")
                }
            }
        }
    }

    if (editingMorningTime) {
        NotificationTimePickerDialog(
            title = "Horário do briefing matinal",
            initialTime = prefs.morningBriefingTime,
            presets = LocalNotificationPrefs.MORNING_TIME_PRESETS,
            onDismiss = { editingMorningTime = false },
            onSave = { chosen ->
                editingMorningTime = false
                onUpdatePrefs { it.copy(morningBriefingTime = chosen) }
            },
        )
    }

    if (editingEveningTime) {
        NotificationTimePickerDialog(
            title = "Horário do check-in noturno",
            initialTime = prefs.eveningCheckinTime,
            presets = LocalNotificationPrefs.EVENING_TIME_PRESETS,
            onDismiss = { editingEveningTime = false },
            onSave = { chosen ->
                editingEveningTime = false
                onUpdatePrefs { it.copy(eveningCheckinTime = chosen) }
            },
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NotificationTimePickerDialog(
    title: String,
    initialTime: String,
    presets: List<String>,
    onDismiss: () -> Unit,
    onSave: (String) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    var text by remember(initialTime) { mutableStateOf(initialTime) }
    val valid = isValidHhMm(text)

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    presets.forEach { preset ->
                        val selected = text.trim() == preset
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(RoutineRadius.MD))
                                .background(if (selected) cs.primary else cs.surfaceContainerHighest)
                                .clickable { text = preset }
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                        ) {
                            Text(
                                text = preset,
                                style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                                color = if (selected) cs.onPrimary else cs.onSurface,
                            )
                        }
                    }
                }
                OutlinedTextField(
                    value = text,
                    onValueChange = { if (it.length <= 5) text = it },
                    label = { Text("Horário (HH:MM)") },
                    placeholder = { Text("07:30") },
                    singleLine = true,
                    isError = text.isNotBlank() && !valid,
                    supportingText = if (text.isNotBlank() && !valid) {
                        { Text("Use formato 24h entre 00:00 e 23:59") }
                    } else {
                        null
                    },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            TextButton(
                enabled = valid,
                onClick = {
                    val parts = text.trim().split(":")
                    val formatted = "${parts[0].padStart(2, '0')}:${parts[1].padStart(2, '0')}"
                    onSave(formatted)
                },
            ) {
                Text("Salvar")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancelar")
            }
        },
    )
}

private fun formatEpochMsLocalHhMm(epochMs: Long): String {
    val local = Instant.fromEpochMilliseconds(epochMs).toLocalDateTime(TimeZone.currentSystemDefault())
    val hh = local.hour.toString().padStart(2, '0')
    val mm = local.minute.toString().padStart(2, '0')
    return "$hh:$mm"
}
