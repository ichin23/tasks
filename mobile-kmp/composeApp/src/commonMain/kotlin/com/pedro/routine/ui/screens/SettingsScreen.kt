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
import androidx.compose.ui.unit.dp
import com.pedro.routine.state.ConnectionStatus
import com.pedro.routine.state.RoutineAppConfig
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.SegmentedPillTabs
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono

@Composable
fun SettingsScreen(
    state: RoutineUiState,
    onBack: () -> Unit,
    onSaveConfig: (RoutineAppConfig) -> Unit,
    onSetDarkTheme: (Boolean) -> Unit,
    onToggleHideSleep: () -> Unit,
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
    }
}
