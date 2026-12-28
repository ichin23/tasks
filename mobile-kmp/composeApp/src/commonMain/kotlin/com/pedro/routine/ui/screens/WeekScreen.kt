package com.pedro.routine.ui.screens

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.durationMinutes
import com.pedro.routine.model.formatDatePt
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.formatShortDayMonth
import com.pedro.routine.model.localDate
import com.pedro.routine.model.sundayWeekDates
import com.pedro.routine.model.todayLocal
import com.pedro.routine.model.weekdayShortPt
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.ExpressiveSprings
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.neumorphicRaised
import kotlinx.datetime.LocalDate

@Composable
fun WeekScreen(
    state: RoutineUiState,
    onShiftWeek: (Int) -> Unit,
    onResetWeek: () -> Unit,
    onSelectDate: (LocalDate) -> Unit,
    onToggleHideSleep: () -> Unit,
    onToggleBlockLock: (TimeBlock) -> Unit,
    onMarkBlockDone: (TimeBlock) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val today = todayLocal()
    val weekDates = sundayWeekDates(today, state.selectedWeekOffset)
    val selectedDate = if (state.selectedDate in weekDates) state.selectedDate else weekDates.firstOrNull { it == today } ?: weekDates.first()

    val allBlocks = state.overview?.blocks
        .orEmpty()
        .filter { !it.isSkipped }
        .filter { !state.config.hideSleepInWeek || it.kind != BlockKind.SLEEP }

    val blocksByDate = allBlocks.groupBy { it.localDate() }
    val dayBlocks = blocksByDate[selectedDate].orEmpty().sortedBy { it.startAt }
    val totalDayMinutes = dayBlocks.sumOf { it.durationMinutes() }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 104.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        // Header with Sunday-first week range and < / > navigation
        item(key = "week_header") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text(
                        text = "Semana",
                        style = MaterialTheme.typography.headlineSmall,
                        color = cs.onSurface,
                    )
                    Text(
                        text = "${formatShortDayMonth(weekDates.first())} – ${formatShortDayMonth(weekDates.last())} (Dom a Sáb)",
                        style = MaterialTheme.typography.bodySmall.copy(fontFamily = ext.monoFont),
                        color = cs.onSurfaceVariant,
                    )
                }

                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (state.selectedWeekOffset != 0) {
                        TextButton(onClick = onResetWeek) {
                            Text("Hoje")
                        }
                    }
                    IconButton(onClick = { onShiftWeek(-1) }) {
                        Icon(RoutineIcons.ChevronLeft, contentDescription = "Semana anterior", tint = cs.onSurface)
                    }
                    IconButton(onClick = { onShiftWeek(1) }) {
                        Icon(RoutineIcons.ChevronRight, contentDescription = "Próxima semana", tint = cs.onSurface)
                    }
                }
            }
        }

        // Sunday-first 7-day strip (Dom -> Sáb)
        item(key = "week_strip") {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .neumorphicRaised(RoundedCornerShape(RoutineRadius.XL))
                    .padding(horizontal = 8.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                weekDates.forEach { date ->
                    val isSelected = date == selectedDate
                    val isToday = date == today
                    val count = blocksByDate[date]?.size ?: 0
                    val bg by animateColorAsState(
                        targetValue = when {
                            isSelected -> cs.primary
                            isToday -> cs.secondaryContainer
                            else -> cs.surfaceContainer.copy(alpha = 0f)
                        },
                        animationSpec = ExpressiveSprings.defaultEffects(),
                        label = "day_bg_${date.dayOfMonth}",
                    )
                    val fg = when {
                        isSelected -> cs.onPrimary
                        isToday -> cs.onSecondaryContainer
                        else -> cs.onSurface
                    }

                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .defaultMinSize(minHeight = 64.dp)
                            .clip(RoundedCornerShape(RoutineRadius.LG))
                            .background(bg)
                            .clickable { onSelectDate(date) }
                            .padding(vertical = 8.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = weekdayShortPt(date.dayOfWeek),
                            style = MaterialTheme.typography.labelSmall,
                            color = fg.copy(alpha = if (isSelected) 0.9f else 0.7f),
                        )
                        Text(
                            text = date.dayOfMonth.toString(),
                            style = MaterialTheme.typography.titleMedium.copy(
                                fontFamily = ext.monoFont,
                                fontWeight = FontWeight.Bold,
                            ),
                            color = fg,
                        )
                        Box(
                            modifier = Modifier
                                .size(5.dp)
                                .clip(CircleShape)
                                .background(
                                    if (count > 0) {
                                        if (isSelected) cs.onPrimary else cs.secondary
                                    } else {
                                        cs.surface.copy(alpha = 0f)
                                    },
                                ),
                        )
                    }
                }
            }
        }

        // Day summary + sleep filter chip
        item(key = "day_bar") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text(
                        text = formatDatePt(selectedDate),
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    Text(
                        text = "${dayBlocks.size} blocos · ${formatDurationMinutes(totalDayMinutes)}",
                        style = MaterialTheme.typography.bodySmall.copy(fontFamily = ext.monoFont),
                        color = cs.onSurfaceVariant,
                    )
                }
                FilterChip(
                    selected = !state.config.hideSleepInWeek,
                    onClick = onToggleHideSleep,
                    label = {
                        Text(
                            text = if (state.config.hideSleepInWeek) "Mostrar sono" else "Com sono",
                            style = MaterialTheme.typography.labelMedium,
                        )
                    },
                )
            }
        }

        if (dayBlocks.isEmpty()) {
            item(key = "day_empty") {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .neumorphicRaised(RoundedCornerShape(RoutineRadius.LGIncreased))
                        .padding(24.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "Nenhum bloco agendado para este dia.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        } else {
            itemsIndexed(dayBlocks, key = { _, b -> "week_block_${b.id}" }) { idx, block ->
                TimelineBlockRow(
                    block = block,
                    isCurrent = false,
                    showLineBelow = idx < dayBlocks.lastIndex,
                    onToggleDone = { onMarkBlockDone(block) },
                    onToggleLock = { onToggleBlockLock(block) },
                )
                if (idx < dayBlocks.lastIndex) {
                    HorizontalDivider(
                        modifier = Modifier.padding(start = 34.dp),
                        thickness = 1.dp,
                        color = ext.divider,
                    )
                }
            }
        }
    }
}
