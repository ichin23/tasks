package com.pedro.routine.ui.screens

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.PositionedBlock
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.computeGridHourBounds
import com.pedro.routine.model.durationMinutes
import com.pedro.routine.model.formatDatePt
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.formatLocalTime
import com.pedro.routine.model.formatShortDayMonth
import com.pedro.routine.model.layoutOverlappingBlocks
import com.pedro.routine.model.localDate
import com.pedro.routine.model.monthYearHeaderPt
import com.pedro.routine.model.canEditOrDeleteDirectly
import com.pedro.routine.model.isGoogleReadOnly
import com.pedro.routine.model.sundayWeekDates
import com.pedro.routine.model.todayLocal
import com.pedro.routine.model.weekdayShortPt
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.BlockDetailBottomSheet
import com.pedro.routine.ui.theme.ExpressiveSprings
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.SegmentedPillTabs
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.TactileScheduleCard
import com.pedro.routine.ui.theme.blockColorSpec
import com.pedro.routine.ui.theme.rememberMinuteTickInstant
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono
import kotlinx.datetime.LocalDate
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WeekScreen(
    state: RoutineUiState,
    onOpenDrawer: () -> Unit,
    onRefresh: () -> Unit = {},
    onShiftWeek: (Int) -> Unit,
    onResetWeek: () -> Unit,
    onSelectDate: (LocalDate) -> Unit,
    onToggleHideSleep: () -> Unit,
    onToggleBlockLock: (TimeBlock) -> Unit,
    onEditFixedBlock: (blockId: String, title: String, dateLocal: String, startHhmm: String, endHhmm: String) -> Unit = { _, _, _, _, _ -> },
    onDeleteFixedBlock: (blockId: String) -> Unit = {},
    onCompleteBlockSession: (TimeBlock, Int, Boolean?) -> Unit,
    onReportBlockDelay: (TimeBlock, Int) -> Unit,
    onStartFocus: (TimeBlock) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val today = todayLocal()
    val weekDates = remember(today, state.selectedWeekOffset) {
        sundayWeekDates(today, state.selectedWeekOffset)
    }
    val selectedDate = if (state.selectedDate in weekDates) {
        state.selectedDate
    } else {
        weekDates.firstOrNull { it == today } ?: weekDates.first()
    }

    val allTasks = state.overview?.tasks.orEmpty()
    val allProjects = state.overview?.projects.orEmpty()
    val tasksById = remember(allTasks) { allTasks.associateBy { it.id } }
    val projectsById = remember(allProjects) { allProjects.associateBy { it.id } }

    val allBlocks = remember(state.overview?.blocks, state.config.hideSleepInWeek) {
        state.overview?.blocks
            .orEmpty()
            .filter { !it.isSkipped }
            .filter { !state.config.hideSleepInWeek || it.kind != BlockKind.SLEEP }
    }

    val blocksByDate = remember(allBlocks) { allBlocks.groupBy { it.localDate() } }
    val dayBlocks = remember(blocksByDate, selectedDate) {
        blocksByDate[selectedDate].orEmpty().sortedBy { it.startAt }
    }
    val totalDayMinutes = remember(dayBlocks) { dayBlocks.sumOf { it.durationMinutes() } }

    // 0 = Visual Hour-Grid (default), 1 = Compact List
    var viewMode by remember { mutableIntStateOf(0) }
    var inspectingBlock by remember { mutableStateOf<TimeBlock?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding(),
    ) {
        // Fixed Header + Day Pill Strip + Controls
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 10.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // Month/Year Header + Week Navigation
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    TactileCircleIconButton(
                        icon = RoutineIcons.Menu,
                        contentDescription = "Abrir menu",
                        onClick = onOpenDrawer,
                    )
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = monthYearHeaderPt(weekDates),
                            style = MaterialTheme.typography.headlineSmall,
                            color = cs.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "${formatShortDayMonth(weekDates.first())} – ${formatShortDayMonth(weekDates.last())} · Dom a Sáb",
                            style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                            color = cs.onSurfaceVariant,
                        )
                    }
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (state.selectedWeekOffset != 0) {
                        Box(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(cs.primaryContainer)
                                .clickable(onClick = onResetWeek)
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                        ) {
                            Text(
                                text = "Hoje",
                                style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                                color = cs.onPrimaryContainer,
                            )
                        }
                    }
                    TactileCircleIconButton(
                        icon = RoutineIcons.ChevronLeft,
                        contentDescription = "Semana anterior",
                        onClick = { onShiftWeek(-1) },
                    )
                    TactileCircleIconButton(
                        icon = RoutineIcons.ChevronRight,
                        contentDescription = "Próxima semana",
                        onClick = { onShiftWeek(1) },
                    )
                }
            }

            // Sunday-first 7-Day High-Contrast Pill Strip (Dom -> Sáb)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL), elevation = 5.dp)
                    .padding(horizontal = 6.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                weekDates.forEach { date ->
                    val isSelected = date == selectedDate
                    val isToday = date == today
                    val count = blocksByDate[date]?.size ?: 0
                    val bg by animateColorAsState(
                        targetValue = if (isSelected) ext.pillActiveBg else Color.Transparent,
                        animationSpec = ExpressiveSprings.fastEffects(),
                        label = "day_pill_bg_${date.dayOfMonth}",
                    )
                    val fg by animateColorAsState(
                        targetValue = when {
                            isSelected -> ext.pillActiveFg
                            isToday -> cs.primary
                            else -> cs.onSurface
                        },
                        animationSpec = ExpressiveSprings.fastEffects(),
                        label = "day_pill_fg_${date.dayOfMonth}",
                    )
                    val dotCount = when {
                        count == 0 -> 0
                        count <= 2 -> 1
                        count <= 4 -> 2
                        else -> 3
                    }

                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .defaultMinSize(minHeight = 66.dp)
                            .clip(RoundedCornerShape(20.dp))
                            .background(bg, RoundedCornerShape(20.dp))
                            .then(
                                if (isToday && !isSelected) {
                                    Modifier.border(1.5.dp, cs.primary.copy(alpha = 0.7f), RoundedCornerShape(20.dp))
                                } else {
                                    Modifier
                                },
                            )
                            .clickable { onSelectDate(date) }
                            .padding(vertical = 8.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = weekdayShortPt(date.dayOfWeek),
                            style = MaterialTheme.typography.labelSmall,
                            color = fg.copy(alpha = if (isSelected) 0.78f else 0.7f),
                        )
                        Text(
                            text = date.dayOfMonth.toString(),
                            style = MaterialTheme.typography.titleMedium.tabularMono(ext.monoFont).copy(
                                fontWeight = FontWeight.Bold,
                            ),
                            color = fg,
                        )
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(3.dp),
                            modifier = Modifier.height(5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            repeat(dotCount) {
                                Box(
                                    modifier = Modifier
                                        .size(4.dp)
                                        .clip(CircleShape)
                                        .background(if (isSelected) ext.pillActiveFg.copy(alpha = 0.75f) else cs.primary),
                                )
                            }
                        }
                    }
                }
            }

            // Day Summary + View Toggle (Grade | Lista) + Sleep Pill
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = formatDatePt(selectedDate),
                        style = MaterialTheme.typography.titleSmall,
                        color = cs.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "${dayBlocks.size} blocos · ${formatDurationMinutes(totalDayMinutes)}",
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                    )
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    val showSleep = !state.config.hideSleepInWeek
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(if (showSleep) cs.secondaryContainer else cs.surfaceContainer)
                            .clickable(onClick = onToggleHideSleep)
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                    ) {
                        Text(
                            text = "Sono",
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontWeight = if (showSleep) FontWeight.Bold else FontWeight.Medium,
                            ),
                            color = if (showSleep) cs.onSecondaryContainer else cs.onSurfaceVariant,
                        )
                    }

                    SegmentedPillTabs(
                        labels = listOf("Grade", "Lista"),
                        selectedIndex = viewMode,
                        onSelect = { viewMode = it },
                        modifier = Modifier.width(134.dp),
                    )
                }
            }
        }

        // Day Body: Visual Hour-Grid or Compact List wrapped in Pull-to-Refresh
        PullToRefreshBox(
            isRefreshing = state.isLoading,
            onRefresh = onRefresh,
            modifier = Modifier.weight(1f).fillMaxWidth(),
        ) {
            if (dayBlocks.isEmpty()) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState()),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 12.dp)
                            .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                            .padding(24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = "Nenhum bloco agendado",
                                style = MaterialTheme.typography.titleMedium,
                                color = cs.onSurface,
                            )
                            Text(
                                text = "Use o botão + para encaixar uma tarefa ou pedir ao agente para planejar este dia.",
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                        }
                    }
                }
            } else if (viewMode == 0) {
                VisualHourGrid(
                    dayBlocks = dayBlocks,
                    isToday = selectedDate == today,
                    onBlockClick = { inspectingBlock = it },
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 4.dp, bottom = 120.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(dayBlocks, key = { "week_list_${it.id}" }) { block ->
                        val linkedTask = block.refId?.let { tasksById[it] }
                        val linkedProject = linkedTask?.projectId?.let { projectsById[it] }
                        TactileScheduleCard(
                            block = block,
                            isCurrent = false,
                            projectLabel = linkedProject?.name,
                            onClick = { inspectingBlock = block },
                            onToggleDone = { onCompleteBlockSession(block, block.durationMinutes(), null) },
                        )
                    }
                }
            }
        }
    }

    val readOnlyGoogleBlockIds = remember(state.googleCalendarStatus?.readOnlyBlockIds) {
        state.googleCalendarStatus?.readOnlyBlockIds?.toSet().orEmpty()
    }
    inspectingBlock?.let { block ->
        val linkedTask = block.refId?.let { tasksById[it] }
        val linkedProject = linkedTask?.projectId?.let { projectsById[it] }
        BlockDetailBottomSheet(
            block = block,
            linkedTask = linkedTask,
            linkedProject = linkedProject,
            isGoogleReadOnly = block.isGoogleReadOnly(readOnlyGoogleBlockIds),
            canEditOrDelete = block.canEditOrDeleteDirectly(readOnlyGoogleBlockIds),
            onDismiss = { inspectingBlock = null },
            onStartFocus = { onStartFocus(block) },
            onCompleteBlock = { onCompleteBlockSession(block, block.durationMinutes(), null) },
            onCompleteWholeTask = { onCompleteBlockSession(block, block.durationMinutes(), true) },
            onDelayTask = { extra -> onReportBlockDelay(block, extra) },
            onToggleLock = { onToggleBlockLock(block) },
            onEditFixedBlock = { title, dateLocal, startHhmm, endHhmm ->
                onEditFixedBlock(block.id, title, dateLocal, startHhmm, endHhmm)
            },
            onDeleteFixedBlock = { onDeleteFixedBlock(block.id) },
        )
    }
}

@Composable
private fun VisualHourGrid(
    dayBlocks: List<TimeBlock>,
    isToday: Boolean,
    onBlockClick: (TimeBlock) -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val density = LocalDensity.current

    val bounds = remember(dayBlocks) { computeGridHourBounds(dayBlocks) }
    val positioned = remember(dayBlocks) { layoutOverlappingBlocks(dayBlocks) }
    val hourHeight: Dp = 76.dp
    val totalHours = (bounds.endHour - bounds.startHour).coerceAtLeast(1)
    val totalGridHeight = hourHeight * totalHours
    val startMinuteOffset = bounds.startHour * 60

    val nowTick = rememberMinuteTickInstant()
    val nowLocal = nowTick.toLocalDateTime(TimeZone.currentSystemDefault())
    val nowMinuteOfDay = nowLocal.hour * 60 + nowLocal.minute

    val scrollState = rememberScrollState()

    // Auto-scroll smoothly near current time (if today) or 1h before first block
    LaunchedEffect(dayBlocks.firstOrNull()?.id, isToday, bounds.startHour) {
        val targetMinute = if (isToday && nowMinuteOfDay in startMinuteOffset..(bounds.endHour * 60)) {
            (nowMinuteOfDay - 90).coerceAtLeast(startMinuteOffset)
        } else {
            val firstMin = positioned.minOfOrNull { it.startMinuteOfDay } ?: startMinuteOffset
            (firstMin - 45).coerceAtLeast(startMinuteOffset)
        }
        val offsetDp = hourHeight * ((targetMinute - startMinuteOffset) / 60f)
        val px = with(density) { offsetDp.toPx().toInt() }
        scrollState.scrollTo(px.coerceAtLeast(0))
    }

    Column(
        modifier = modifier
            .verticalScroll(scrollState)
            .padding(start = 16.dp, end = 20.dp, top = 6.dp, bottom = 120.dp),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(totalGridHeight + 16.dp),
        ) {
            // Hour labels + horizontal grid hairlines
            for (h in bounds.startHour..bounds.endHour) {
                val yOffset = hourHeight * (h - bounds.startHour)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .offset(y = yOffset),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "${(h % 24).toString().padStart(2, '0')}h",
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant.copy(alpha = 0.72f),
                        modifier = Modifier.width(38.dp),
                    )
                    Spacer(Modifier.width(8.dp))
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(1.dp)
                            .background(ext.divider),
                    )
                }
            }

            // Positioned proportional block cards
            BoxWithConstraints(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 46.dp, top = 6.dp)
                    .height(totalGridHeight),
            ) {
                val gridWidth = maxWidth
                val colGap = 6.dp

                positioned.forEach { item ->
                    val topDp = hourHeight * ((item.startMinuteOfDay - startMinuteOffset) / 60f)
                    val durationMins = (item.endMinuteOfDay - item.startMinuteOfDay).coerceAtLeast(15)
                    val rawHeightDp = hourHeight * (durationMins / 60f) - 4.dp
                    val cardHeight = rawHeightDp.coerceAtLeast(44.dp)

                    val cols = item.columnCount.coerceAtLeast(1)
                    val colWidth = (gridWidth - colGap * (cols - 1)) / cols
                    val colX = (colWidth + colGap) * item.columnIndex

                    GridBlockCard(
                        item = item,
                        height = cardHeight,
                        onClick = { onBlockClick(item.block) },
                        modifier = Modifier
                            .offset(x = colX, y = topDp)
                            .width(colWidth)
                            .height(cardHeight),
                    )
                }

                // Live "Now" indicator line
                if (isToday && nowMinuteOfDay in startMinuteOffset..(bounds.endHour * 60)) {
                    val nowY = hourHeight * ((nowMinuteOfDay - startMinuteOffset) / 60f)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .offset(x = (-4).dp, y = nowY - 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(8.dp)
                                .clip(CircleShape)
                                .background(cs.primary),
                        )
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(2.dp)
                                .background(cs.primary),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun GridBlockCard(
    item: PositionedBlock,
    height: Dp,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val block = item.block
    val spec = blockColorSpec(block.kind)
    val isDone = block.status == BlockStatus.COMPLETED
    val isCompact = height < 62.dp

    val cardBg = if (isDone) cs.surfaceContainerLow else spec.wash
    val barColor = if (isDone) ext.success else spec.accent
    val titleColor = if (isDone) cs.onSurfaceVariant else spec.onWash

    Row(
        modifier = modifier
            .tactileCard(
                shape = RoundedCornerShape(16.dp),
                backgroundColor = cardBg,
                elevation = 4.dp,
            )
            .clickable(onClick = onClick)
            .padding(start = 6.dp, end = 10.dp, top = 7.dp, bottom = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(4.dp)
                .fillMaxHeight()
                .clip(CircleShape)
                .background(barColor),
        )
        Spacer(Modifier.width(9.dp))
        Column(
            modifier = Modifier.weight(1f).height(IntrinsicSize.Min),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            if (!isCompact) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = "${formatLocalTime(block.startAt)} – ${formatLocalTime(block.endAt)}",
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        color = if (isDone) cs.onSurfaceVariant else spec.onWash.copy(alpha = 0.72f),
                        maxLines = 1,
                        overflow = TextOverflow.Clip,
                    )
                    if (block.isLocked && block.kind != BlockKind.WORK && block.kind != BlockKind.SLEEP) {
                        Icon(
                            imageVector = RoutineIcons.lock(true),
                            contentDescription = "Travado",
                            tint = cs.tertiary,
                            modifier = Modifier.size(12.dp),
                        )
                    }
                    if (isDone) {
                        Icon(
                            imageVector = RoutineIcons.Check,
                            contentDescription = "Concluído",
                            tint = ext.success,
                            modifier = Modifier.size(12.dp),
                        )
                    }
                }
            }
            Text(
                text = block.title,
                style = MaterialTheme.typography.titleSmall.copy(
                    fontSize = if (isCompact) 13.sp else 14.sp,
                    fontWeight = FontWeight.SemiBold,
                    textDecoration = if (isDone) TextDecoration.LineThrough else TextDecoration.None,
                ),
                color = titleColor,
                maxLines = if (isCompact) 1 else 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
