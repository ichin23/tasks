package com.pedro.routine.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.MediaItem
import com.pedro.routine.model.MediaKind
import com.pedro.routine.model.MediaStatus
import com.pedro.routine.model.filterMediaItems
import com.pedro.routine.model.formatTagsInput
import com.pedro.routine.model.parseTagsInput
import com.pedro.routine.model.validateMediaFormInput
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.SegmentedPillTabs
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono

const val DEFAULT_MEDIA_RECOMMENDATION_PROMPT =
    "Baseado na minha lista de coisas para ler, ouvir e assistir, me recomende algo sobre: "

@Composable
fun mediaKindIcon(kind: MediaKind): ImageVector = when (kind) {
    MediaKind.READ -> RoutineIcons.ReadBook
    MediaKind.LISTEN -> RoutineIcons.Headphones
    MediaKind.WATCH -> RoutineIcons.VideoPlay
}

@Composable
fun mediaKindAccent(kind: MediaKind): Color {
    val cs = MaterialTheme.colorScheme
    return when (kind) {
        MediaKind.READ -> cs.primary
        MediaKind.LISTEN -> cs.secondary
        MediaKind.WATCH -> cs.tertiary
    }
}

@Composable
fun mediaKindOnAccent(kind: MediaKind): Color {
    val cs = MaterialTheme.colorScheme
    return when (kind) {
        MediaKind.READ -> cs.onPrimary
        MediaKind.LISTEN -> cs.onSecondary
        MediaKind.WATCH -> cs.onTertiary
    }
}

@Composable
fun MediaListsScreen(
    state: RoutineUiState,
    onOpenDrawer: () -> Unit,
    onCreateItem: (MediaKind, String, String, String?, List<String>) -> Unit,
    onUpdateItem: (String, MediaKind, String, String, String?, List<String>, MediaStatus) -> Unit,
    onSetStatus: (String, MediaStatus) -> Unit,
    onDeleteItem: (String) -> Unit,
    onAskRecommendation: (String) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val counts = state.mediaCounts

    var selectedKind by remember { mutableStateOf<MediaKind?>(null) }
    var statusTab by remember { mutableIntStateOf(0) } // 0 = Ativos, 1 = Concluídos
    var searchQuery by remember { mutableStateOf("") }
    var showCreateSheet by remember { mutableStateOf(false) }
    var editingItem by remember { mutableStateOf<MediaItem?>(null) }

    val showDone = statusTab == 1
    val filteredItems = remember(state.mediaItems, selectedKind, showDone, searchQuery) {
        filterMediaItems(
            items = state.mediaItems,
            kindFilter = selectedKind,
            showDone = showDone,
            query = searchQuery,
        )
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        // Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.weight(1f),
            ) {
                TactileCircleIconButton(
                    icon = RoutineIcons.Menu,
                    contentDescription = "Abrir menu",
                    onClick = onOpenDrawer,
                )
                Column {
                    Text(
                        text = "Listas",
                        style = MaterialTheme.typography.headlineSmall,
                        color = cs.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "${counts.totalActive} ativos · ${counts.done} concluídos",
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                    )
                }
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (state.effectiveModules.agent) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(cs.primaryContainer)
                            .clickable { onAskRecommendation(DEFAULT_MEDIA_RECOMMENDATION_PROMPT) }
                            .padding(horizontal = 12.dp, vertical = 9.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Icon(
                                imageVector = RoutineIcons.agent(filled = true),
                                contentDescription = null,
                                tint = cs.onPrimaryContainer,
                                modifier = Modifier.size(14.dp),
                            )
                            Text(
                                text = "Indicar",
                                style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                                color = cs.onPrimaryContainer,
                            )
                        }
                    }
                }
                TactileCircleIconButton(
                    icon = RoutineIcons.Add,
                    contentDescription = "Adicionar item na lista",
                    onClick = { showCreateSheet = true },
                    tint = cs.primary,
                )
            }
        }

        // Category pills
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            MediaFilterPill(
                label = "Todos",
                count = counts.totalActive,
                selected = selectedKind == null,
                accentColor = cs.primary,
                onAccentColor = cs.onPrimary,
                onClick = { selectedKind = null },
            )
            MediaFilterPill(
                label = "Ler",
                count = counts.activeRead,
                selected = selectedKind == MediaKind.READ,
                accentColor = mediaKindAccent(MediaKind.READ),
                onAccentColor = mediaKindOnAccent(MediaKind.READ),
                icon = RoutineIcons.ReadBook,
                onClick = { selectedKind = MediaKind.READ },
            )
            MediaFilterPill(
                label = "Ouvir",
                count = counts.activeListen,
                selected = selectedKind == MediaKind.LISTEN,
                accentColor = mediaKindAccent(MediaKind.LISTEN),
                onAccentColor = mediaKindOnAccent(MediaKind.LISTEN),
                icon = RoutineIcons.Headphones,
                onClick = { selectedKind = MediaKind.LISTEN },
            )
            MediaFilterPill(
                label = "Assistir",
                count = counts.activeWatch,
                selected = selectedKind == MediaKind.WATCH,
                accentColor = mediaKindAccent(MediaKind.WATCH),
                onAccentColor = mediaKindOnAccent(MediaKind.WATCH),
                icon = RoutineIcons.VideoPlay,
                onClick = { selectedKind = MediaKind.WATCH },
            )
        }

        // Status switch + search
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            SegmentedPillTabs(
                labels = listOf("Ativos", "Concluídos"),
                selectedIndex = statusTab,
                onSelect = { statusTab = it },
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = searchQuery,
                onValueChange = { searchQuery = it },
                placeholder = { Text("Buscar por título, motivo ou tag...") },
                singleLine = true,
                trailingIcon = {
                    if (searchQuery.isNotEmpty()) {
                        IconButton(onClick = { searchQuery = "" }) {
                            Icon(
                                imageVector = RoutineIcons.Close,
                                contentDescription = "Limpar busca",
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                },
                shape = RoundedCornerShape(RoutineRadius.LG),
                modifier = Modifier.fillMaxWidth(),
            )
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 4.dp, bottom = 120.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            if (filteredItems.isEmpty()) {
                item(key = "media_empty_state") {
                    val hasAnyItems = state.mediaItems.isNotEmpty()
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                            .padding(22.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = if (!hasAnyItems) {
                                "Sua lista ainda está vazia"
                            } else if (showDone) {
                                "Nenhum item concluído encontrado"
                            } else {
                                "Nenhum item corresponde ao filtro"
                            },
                            style = MaterialTheme.typography.titleMedium,
                            color = cs.onSurface,
                        )
                        Text(
                            text = if (!hasAnyItems) {
                                "Salve livros, podcasts, vídeos ou artigos junto com o motivo — depois peça aos agentes uma recomendação quando precisar."
                            } else {
                                "Tente limpar a busca ou trocar a categoria selecionada."
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                        if (!hasAnyItems) {
                            ExpressiveActionButton(
                                onClick = { showCreateSheet = true },
                                containerColor = cs.primary,
                                contentColor = cs.onPrimary,
                            ) {
                                Icon(RoutineIcons.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                                Text("Adicionar primeiro item", style = MaterialTheme.typography.labelLarge)
                            }
                        }
                    }
                }
            } else {
                items(filteredItems, key = { "media_${it.id}" }) { item ->
                    MediaItemCard(
                        item = item,
                        onEdit = { editingItem = item },
                        onSetStatus = { newStatus -> onSetStatus(item.id, newStatus) },
                    )
                }
            }
        }
    }

    if (showCreateSheet) {
        MediaItemSheet(
            initialItem = null,
            initialKind = selectedKind ?: MediaKind.READ,
            onDismiss = { showCreateSheet = false },
            onSaveNew = { kind, title, reason, url, tags ->
                onCreateItem(kind, title, reason, url, tags)
                showCreateSheet = false
            },
            onSaveEdit = { _, _, _, _, _, _, _ -> },
            onDelete = {},
        )
    }

    editingItem?.let { current ->
        MediaItemSheet(
            initialItem = current,
            initialKind = current.kind,
            onDismiss = { editingItem = null },
            onSaveNew = { _, _, _, _, _ -> },
            onSaveEdit = { id, kind, title, reason, url, tags, status ->
                onUpdateItem(id, kind, title, reason, url, tags, status)
                editingItem = null
            },
            onDelete = { id ->
                onDeleteItem(id)
                editingItem = null
            },
        )
    }
}

@Composable
private fun MediaFilterPill(
    label: String,
    count: Int,
    selected: Boolean,
    accentColor: Color,
    onAccentColor: Color,
    icon: ImageVector? = null,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val bg = if (selected) accentColor else cs.surfaceContainer
    val fg = if (selected) onAccentColor else cs.onSurface

    Row(
        modifier = Modifier
            .clip(CircleShape)
            .background(bg, CircleShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = fg,
                modifier = Modifier.size(15.dp),
            )
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge.copy(
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            ),
            color = fg,
        )
        Text(
            text = count.toString(),
            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
            color = fg.copy(alpha = 0.8f),
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MediaItemCard(
    item: MediaItem,
    onEdit: () -> Unit,
    onSetStatus: (MediaStatus) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val uriHandler = LocalUriHandler.current
    val accent = mediaKindAccent(item.kind)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(RoundedCornerShape(RoutineRadius.XL))
            .clickable(onClick = onEdit)
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // Top metadata bar
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(accent.copy(alpha = 0.16f))
                        .padding(horizontal = 10.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Icon(
                        imageVector = mediaKindIcon(item.kind),
                        contentDescription = null,
                        tint = accent,
                        modifier = Modifier.size(13.dp),
                    )
                    Text(
                        text = item.kind.labelPt,
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = accent,
                    )
                }

                if (item.status == MediaStatus.IN_PROGRESS) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(cs.primaryContainer)
                            .padding(horizontal = 9.dp, vertical = 4.dp),
                    ) {
                        Text(
                            text = "Em andamento",
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = cs.onPrimaryContainer,
                        )
                    }
                } else if (item.status == MediaStatus.DONE) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(ext.success.copy(alpha = 0.18f))
                            .padding(horizontal = 9.dp, vertical = 4.dp),
                    ) {
                        Text(
                            text = "Concluído",
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = ext.success,
                        )
                    }
                }
            }

            IconButton(
                onClick = onEdit,
                modifier = Modifier.size(32.dp),
            ) {
                Icon(
                    imageVector = RoutineIcons.Edit,
                    contentDescription = "Editar item",
                    tint = cs.onSurfaceVariant,
                    modifier = Modifier.size(17.dp),
                )
            }
        }

        // Title
        Text(
            text = item.title,
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
            color = cs.onSurface,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )

        // Reason highlight block
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(RoutineRadius.MD))
                .background(cs.surfaceContainer)
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Text(
                text = "Por que salvei",
                style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                color = accent,
            )
            Text(
                text = item.reason,
                style = MaterialTheme.typography.bodyMedium,
                color = cs.onSurface,
                maxLines = 4,
                overflow = TextOverflow.Ellipsis,
            )
        }

        // Link + tags
        if (!item.url.isNullOrBlank() || item.tags.isNotEmpty()) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                item.url?.takeIf { it.isNotBlank() }?.let { link ->
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(cs.primary.copy(alpha = 0.14f))
                            .clickable { runCatching { uriHandler.openUri(link) } }
                            .padding(horizontal = 10.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Icon(
                            imageVector = RoutineIcons.ExternalLink,
                            contentDescription = null,
                            tint = cs.primary,
                            modifier = Modifier.size(13.dp),
                        )
                        Text(
                            text = "Abrir link",
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = cs.primary,
                        )
                    }
                }
                item.tags.forEach { tag ->
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(cs.surfaceContainerHighest)
                            .padding(horizontal = 9.dp, vertical = 5.dp),
                    ) {
                        Text(
                            text = "#$tag",
                            style = MaterialTheme.typography.labelSmall,
                            color = cs.onSurfaceVariant,
                        )
                    }
                }
            }
        }

        // Quick status actions
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            when (item.status) {
                MediaStatus.QUEUED -> {
                    QuickStatusChip(
                        label = "Começar",
                        highlighted = true,
                        accent = accent,
                        onClick = { onSetStatus(MediaStatus.IN_PROGRESS) },
                    )
                    QuickStatusChip(
                        label = "Concluir",
                        highlighted = false,
                        accent = ext.success,
                        onClick = { onSetStatus(MediaStatus.DONE) },
                    )
                }

                MediaStatus.IN_PROGRESS -> {
                    QuickStatusChip(
                        label = "Concluir",
                        highlighted = true,
                        accent = ext.success,
                        onClick = { onSetStatus(MediaStatus.DONE) },
                    )
                    QuickStatusChip(
                        label = "Na fila",
                        highlighted = false,
                        accent = cs.onSurfaceVariant,
                        onClick = { onSetStatus(MediaStatus.QUEUED) },
                    )
                }

                MediaStatus.DONE -> {
                    QuickStatusChip(
                        label = "Reabrir",
                        highlighted = false,
                        accent = cs.primary,
                        onClick = { onSetStatus(MediaStatus.QUEUED) },
                    )
                }
            }
        }
    }
}

@Composable
private fun QuickStatusChip(
    label: String,
    highlighted: Boolean,
    accent: Color,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val bg = if (highlighted) accent.copy(alpha = 0.18f) else cs.surfaceContainerHighest
    val fg = if (highlighted) accent else cs.onSurfaceVariant

    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(bg)
            .clickable(onClick = onClick)
            .padding(horizontal = 13.dp, vertical = 7.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
            color = fg,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MediaItemSheet(
    initialItem: MediaItem?,
    initialKind: MediaKind = MediaKind.READ,
    onDismiss: () -> Unit,
    onSaveNew: (MediaKind, String, String, String?, List<String>) -> Unit,
    onSaveEdit: (String, MediaKind, String, String, String?, List<String>, MediaStatus) -> Unit,
    onDelete: (String) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val isEditing = initialItem != null

    var kind by remember(initialItem, initialKind) { mutableStateOf(initialItem?.kind ?: initialKind) }
    var title by remember(initialItem) { mutableStateOf(initialItem?.title.orEmpty()) }
    var reason by remember(initialItem) { mutableStateOf(initialItem?.reason.orEmpty()) }
    var url by remember(initialItem) { mutableStateOf(initialItem?.url.orEmpty()) }
    var tagsRaw by remember(initialItem) { mutableStateOf(formatTagsInput(initialItem?.tags.orEmpty())) }
    var status by remember(initialItem) { mutableStateOf(initialItem?.status ?: MediaStatus.QUEUED) }
    var confirmDelete by remember(initialItem) { mutableStateOf(false) }
    var attemptedSubmit by remember(initialItem) { mutableStateOf(false) }

    val validation = remember(title, reason, url) { validateMediaFormInput(title, reason, url) }
    val canSubmit = title.isNotBlank() && reason.isNotBlank()

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = cs.surfaceContainerHigh,
        contentColor = cs.onSurface,
        shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .imePadding()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 22.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(
                text = if (isEditing) "Editar item" else "Salvar na lista",
                style = MaterialTheme.typography.headlineSmall,
                color = cs.onSurface,
            )

            // Kind selector
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                MediaKind.entries.forEach { entry ->
                    val selected = entry == kind
                    val accent = mediaKindAccent(entry)
                    val onAccent = mediaKindOnAccent(entry)
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(CircleShape)
                            .background(if (selected) accent else cs.surfaceContainer)
                            .clickable { kind = entry }
                            .padding(vertical = 10.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            imageVector = mediaKindIcon(entry),
                            contentDescription = null,
                            tint = if (selected) onAccent else cs.onSurfaceVariant,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = entry.labelPt,
                            style = MaterialTheme.typography.labelLarge.copy(
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                            ),
                            color = if (selected) onAccent else cs.onSurface,
                        )
                    }
                }
            }

            OutlinedTextField(
                value = title,
                onValueChange = { title = it },
                label = { Text("Título") },
                placeholder = { Text("Ex.: Meditações — Marco Aurélio") },
                isError = attemptedSubmit && validation.titleError != null,
                supportingText = if (attemptedSubmit && validation.titleError != null) {
                    { Text(validation.titleError!!) }
                } else {
                    null
                },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )

            OutlinedTextField(
                value = reason,
                onValueChange = { reason = it },
                label = { Text("Por que você salvou?") },
                placeholder = { Text("Ex.: para lidar melhor com ansiedade e foco no dia a dia") },
                isError = attemptedSubmit && validation.reasonError != null,
                supportingText = if (attemptedSubmit && validation.reasonError != null) {
                    { Text(validation.reasonError!!) }
                } else {
                    null
                },
                minLines = 3,
                maxLines = 5,
                modifier = Modifier.fillMaxWidth(),
            )

            OutlinedTextField(
                value = url,
                onValueChange = { url = it },
                label = { Text("Link (opcional)") },
                placeholder = { Text("https://...") },
                isError = attemptedSubmit && validation.urlError != null,
                supportingText = if (attemptedSubmit && validation.urlError != null) {
                    { Text(validation.urlError!!) }
                } else {
                    null
                },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )

            OutlinedTextField(
                value = tagsRaw,
                onValueChange = { tagsRaw = it },
                label = { Text("Tags (opcional, separadas por vírgula)") },
                placeholder = { Text("Ex.: foco, filosofia, carreira") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )

            if (isEditing) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        text = "Status",
                        style = MaterialTheme.typography.labelLarge,
                        color = cs.onSurfaceVariant,
                    )
                    SegmentedPillTabs(
                        labels = listOf("Na fila", "Andamento", "Concluído"),
                        selectedIndex = when (status) {
                            MediaStatus.QUEUED -> 0
                            MediaStatus.IN_PROGRESS -> 1
                            MediaStatus.DONE -> 2
                        },
                        onSelect = { idx ->
                            status = when (idx) {
                                1 -> MediaStatus.IN_PROGRESS
                                2 -> MediaStatus.DONE
                                else -> MediaStatus.QUEUED
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }

            ExpressiveActionButton(
                onClick = {
                    attemptedSubmit = true
                    if (!validation.isValid) return@ExpressiveActionButton
                    val cleanUrl = url.trim().takeIf { it.isNotEmpty() }
                    val parsedTags = parseTagsInput(tagsRaw)
                    if (initialItem != null) {
                        onSaveEdit(
                            initialItem.id,
                            kind,
                            title.trim(),
                            reason.trim(),
                            cleanUrl,
                            parsedTags,
                            status,
                        )
                    } else {
                        onSaveNew(kind, title.trim(), reason.trim(), cleanUrl, parsedTags)
                    }
                },
                enabled = canSubmit,
                containerColor = mediaKindAccent(kind),
                contentColor = mediaKindOnAccent(kind),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = if (isEditing) "Salvar alterações" else "Salvar na lista",
                    style = MaterialTheme.typography.labelLarge,
                )
            }

            if (initialItem != null) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (confirmDelete) {
                        Text(
                            text = "Confirmar exclusão?",
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.error,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            TextButton(onClick = { confirmDelete = false }) {
                                Text("Cancelar")
                            }
                            TextButton(onClick = { onDelete(initialItem.id) }) {
                                Text("Excluir", color = cs.error, fontWeight = FontWeight.Bold)
                            }
                        }
                    } else {
                        TextButton(onClick = { confirmDelete = true }) {
                            Icon(
                                imageVector = RoutineIcons.Trash,
                                contentDescription = null,
                                tint = cs.error,
                                modifier = Modifier.size(16.dp),
                            )
                            Spacer(Modifier.width(6.dp))
                            Text("Excluir item", color = cs.error)
                        }
                        TextButton(onClick = onDismiss) {
                            Text("Fechar")
                        }
                    }
                }
            }
        }
    }
}
