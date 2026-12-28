package com.pedro.routine.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.ChatMessageDto
import com.pedro.routine.model.formatLocalTime
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.neumorphicInset
import com.pedro.routine.ui.theme.neumorphicRaised

@Composable
fun AgentChatScreen(
    state: RoutineUiState,
    prefillPrompt: String?,
    onPrefillConsumed: () -> Unit,
    onSendMessage: (String) -> Unit,
    onUndo: () -> Unit,
    onReschedule: () -> Unit,
    onPickPdf: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    var draft by remember { mutableStateOf("") }
    val listState = rememberLazyListState()

    LaunchedEffect(prefillPrompt) {
        if (!prefillPrompt.isNullOrBlank()) {
            draft = prefillPrompt
            onPrefillConsumed()
        }
    }

    // Always scroll to the latest message when history loads or new messages arrive
    LaunchedEffect(state.chatMessages.size, state.isSendingChat) {
        if (state.chatMessages.isNotEmpty()) {
            listState.animateScrollToItem(state.chatMessages.lastIndex)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .imePadding(),
    ) {
        // Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column {
                Text(
                    text = "Agente pessoal",
                    style = MaterialTheme.typography.headlineSmall,
                    color = cs.onSurface,
                )
                Text(
                    text = "Histórico compartilhado com WhatsApp e Desktop",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                )
            }
            IconButton(onClick = onPickPdf) {
                Icon(
                    imageVector = RoutineIcons.Upload,
                    contentDescription = "Enviar PDF de horário",
                    tint = cs.onSurfaceVariant,
                )
            }
        }

        // Chat message feed
        LazyColumn(
            state = listState,
            modifier = Modifier.weight(1f).fillMaxWidth(),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (state.chatMessages.isEmpty()) {
                item(key = "chat_empty") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 24.dp, horizontal = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = "Converse naturalmente sobre sua rotina",
                            style = MaterialTheme.typography.titleMedium,
                            color = cs.onSurface,
                        )
                        Text(
                            text = "Relate atrasos, peça para dividir o TCC, cadastre a academia ou pergunte se dá para faltar em alguma aula esta semana.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = cs.onSurfaceVariant,
                        )
                    }
                }
            } else {
                items(state.chatMessages, key = { it.id }) { msg ->
                    ChatBubble(msg)
                }
            }

            if (state.isSendingChat) {
                item(key = "typing") {
                    Box(
                        modifier = Modifier
                            .neumorphicRaised(RoundedCornerShape(20.dp, 20.dp, 20.dp, 6.dp), elevation = 4.dp)
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                    ) {
                        Text(
                            text = "Pensando e verificando sua agenda...",
                            style = MaterialTheme.typography.bodyMedium,
                            color = cs.onSurfaceVariant,
                        )
                    }
                }
            }
        }

        // Quick chips (zero-LLM shortcuts + common prompts)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            AssistChip(onClick = onUndo, label = { Text("Desfazer") })
            AssistChip(onClick = onReschedule, label = { Text("Replanejar") })
            AssistChip(
                onClick = { onSendMessage("Como está minha semana?") },
                label = { Text("Resumo da semana") },
            )
            AssistChip(
                onClick = { onSendMessage("Atrasei 1h na tarefa atual, pode ajustar a agenda?") },
                label = { Text("Atrasei 1h") },
            )
            AssistChip(
                onClick = { onSendMessage("Encaixe a academia 4x essa semana") },
                label = { Text("Academia 4x") },
            )
        }

        // Recessed pill inset composer + 48dp send icon button
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .neumorphicInset(CircleShape)
                    .padding(horizontal = 18.dp, vertical = 14.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                if (draft.isEmpty()) {
                    Text(
                        text = "Ex.: atrasei 1h no TCC, reagenda...",
                        style = MaterialTheme.typography.bodyMedium,
                        color = cs.onSurfaceVariant.copy(alpha = 0.7f),
                    )
                }
                BasicTextField(
                    value = draft,
                    onValueChange = { draft = it },
                    textStyle = MaterialTheme.typography.bodyMedium.copy(color = cs.onSurface),
                    cursorBrush = SolidColor(cs.primary),
                    maxLines = 4,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                    keyboardActions = KeyboardActions(
                        onSend = {
                            if (draft.isNotBlank() && !state.isSendingChat) {
                                onSendMessage(draft)
                                draft = ""
                            }
                        },
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
            }

            val canSend = draft.isNotBlank() && !state.isSendingChat
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(CircleShape)
                    .background(if (canSend) cs.primary else cs.surfaceContainerHighest),
                contentAlignment = Alignment.Center,
            ) {
                IconButton(
                    onClick = {
                        if (canSend) {
                            onSendMessage(draft)
                            draft = ""
                        }
                    },
                    enabled = canSend,
                ) {
                    Icon(
                        imageVector = RoutineIcons.Send,
                        contentDescription = "Enviar mensagem",
                        tint = if (canSend) cs.onPrimary else cs.onSurfaceVariant.copy(alpha = 0.5f),
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun ChatBubble(msg: ChatMessageDto) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val isUser = msg.role == "user"

    val sourceLabel = when (msg.source) {
        "agent_whatsapp" -> "WhatsApp"
        "agent_desktop" -> "Desktop"
        "agent_mobile" -> "Celular"
        else -> ""
    }
    val timeLabel = if (msg.createdAt.isNotBlank()) formatLocalTime(msg.createdAt) else ""
    val meta = listOf(sourceLabel, timeLabel).filter { it.isNotBlank() }.joinToString(" · ")

    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = if (isUser) Arrangement.End else Arrangement.Start,
    ) {
        Column(
            modifier = Modifier
                .widthIn(max = 310.dp)
                .then(
                    if (isUser) {
                        Modifier
                            .clip(RoundedCornerShape(20.dp, 20.dp, 6.dp, 20.dp))
                            .background(cs.primaryContainer)
                    } else {
                        Modifier.neumorphicRaised(
                            shape = RoundedCornerShape(20.dp, 20.dp, 20.dp, 6.dp),
                            elevation = 4.dp,
                        )
                    },
                )
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                text = msg.content,
                style = MaterialTheme.typography.bodyMedium,
                color = if (isUser) cs.onPrimaryContainer else cs.onSurface,
            )
            if (meta.isNotBlank()) {
                Text(
                    text = meta,
                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = ext.monoFont),
                    color = if (isUser) ext.onPrimaryContainerMuted else cs.onSurfaceVariant,
                )
            }
        }
    }
}
