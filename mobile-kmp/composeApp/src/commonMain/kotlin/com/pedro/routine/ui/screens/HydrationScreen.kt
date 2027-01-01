package com.pedro.routine.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.HydrationDaySummary
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.UpdateHydrationSettingsRequest
import com.pedro.routine.model.WaterLogEntry
import com.pedro.routine.model.formatHhmm
import com.pedro.routine.model.formatLocalTime
import com.pedro.routine.model.formatWaterVolume
import com.pedro.routine.model.hydrationMotivationCopyPt
import com.pedro.routine.ui.theme.ExpressiveSprings
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.neumorphicInset
import com.pedro.routine.ui.theme.tabularMono
import com.pedro.routine.ui.theme.tactileCard
import kotlinx.coroutines.launch
import kotlinx.datetime.toLocalDateTime
import kotlin.math.PI
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Interactive M3 Expressive Hydration Card for the Today screen.
 * Features a living liquid wave backdrop driven by spatial springs and 1-tap quick-log pills.
 */
@Composable
fun HydrationTodayCard(
    status: HydrationStatus,
    onLogWater: (Int) -> Unit,
    onOpenHydration: () -> Unit,
    localNotificationUiState: LocalNotificationUiState? = null,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val haptics = LocalHapticFeedback.current

    val visualFill = status.progressFraction.coerceIn(0f, 1f)
    val animatedFill by animateFloatAsState(
        targetValue = visualFill,
        animationSpec = ExpressiveSprings.slowSpatial(),
        label = "today_water_fill",
    )

    // Pour slosh impulse when todayTotalMl increases
    var lastTotal by remember { mutableIntStateOf(status.todayTotalMl) }
    val slosh = remember { Animatable(0f) }
    LaunchedEffect(status.todayTotalMl) {
        if (status.todayTotalMl > lastTotal) {
            slosh.snapTo(1f)
            slosh.animateTo(
                targetValue = 0f,
                animationSpec = spring(dampingRatio = 0.45f, stiffness = 140f),
            )
        }
        lastTotal = status.todayTotalMl
    }

    val waterColor by animateColorAsState(
        targetValue = if (status.goalReached) ext.success else cs.primary,
        animationSpec = ExpressiveSprings.defaultEffects(),
        label = "today_water_color",
    )

    val waveTransition = rememberInfiniteTransition(label = "today_water_wave")
    val wavePhase by waveTransition.animateFloat(
        initialValue = 0f,
        targetValue = (2.0 * PI).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 3600, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "today_wave_phase",
    )

    val cardShape = RoundedCornerShape(RoutineRadius.BentoCard)
    val cupMl = status.settings.defaultCupMl.coerceIn(50, 2000)
    val altMl = if (cupMl == 500) 250 else 500
    val nextTime = if (localNotificationUiState != null) {
        if (localNotificationUiState.prefs.enabled && status.settings.enabled) {
            localNotificationUiState.nextHydrationReminderEpochMs
                ?.let { formatLocalTimeFromEpochMs(it) }
                ?.takeIf { it.isNotBlank() }
        } else {
            null
        }
    } else {
        status.nextReminderAt?.let { formatLocalTime(it) }?.takeIf { it.isNotBlank() }
    }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .tactileCard(shape = cardShape)
            .clickable(onClick = onOpenHydration),
    ) {
        // Subtle living water wave fill rising across the card
        Canvas(modifier = Modifier.matchParentSize()) {
            if (animatedFill > 0.005f) {
                val fillTopY = size.height * (1f - animatedFill * 0.88f)
                val baseAmp = 3.5.dp.toPx() + slosh.value * 8.dp.toPx()
                val wavelength = size.width * 0.9f

                // Back soft wave
                val backPath = Path().apply {
                    moveTo(0f, size.height)
                    lineTo(0f, fillTopY)
                    var x = 0f
                    while (x <= size.width + 6f) {
                        val y = fillTopY +
                            sin((x / wavelength) * 2.0 * PI + wavePhase * 0.85 + 1.4).toFloat() * (baseAmp * 0.85f)
                        lineTo(x, y)
                        x += 6f
                    }
                    lineTo(size.width, size.height)
                    close()
                }
                drawPath(backPath, color = waterColor.copy(alpha = if (ext.isDark) 0.14f else 0.10f))

                // Front wave
                val frontPath = Path().apply {
                    moveTo(0f, size.height)
                    lineTo(0f, fillTopY)
                    var x = 0f
                    while (x <= size.width + 6f) {
                        val y = fillTopY +
                            sin((x / wavelength) * 2.0 * PI + wavePhase).toFloat() * baseAmp
                        lineTo(x, y)
                        x += 6f
                    }
                    lineTo(size.width, size.height)
                    close()
                }
                drawPath(
                    path = frontPath,
                    brush = Brush.verticalGradient(
                        colors = listOf(
                            waterColor.copy(alpha = if (ext.isDark) 0.24f else 0.17f),
                            waterColor.copy(alpha = if (ext.isDark) 0.10f else 0.06f),
                        ),
                        startY = fillTopY,
                        endY = size.height,
                    ),
                )
            }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Box(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(CircleShape)
                            .background(waterColor.copy(alpha = 0.18f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = if (status.goalReached) RoutineIcons.Trophy else RoutineIcons.WaterDrop,
                            contentDescription = "Hidratação",
                            tint = waterColor,
                            modifier = Modifier.size(19.dp),
                        )
                    }

                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = "Hidratação",
                                style = MaterialTheme.typography.titleSmall,
                                color = cs.onSurface,
                            )
                            if (status.currentStreakDays > 0) {
                                Box(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(ext.successContainer)
                                        .padding(horizontal = 7.dp, vertical = 2.dp),
                                ) {
                                    Text(
                                        text = "${status.currentStreakDays}d",
                                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont)
                                            .copy(fontWeight = FontWeight.Bold),
                                        color = ext.onSuccessContainer,
                                    )
                                }
                            }
                        }

                        val subText = when {
                            status.goalReached -> "Meta do dia concluída"
                            !status.settings.enabled -> "Lembretes pausados"
                            nextTime != null -> "Próximo lembrete às $nextTime"
                            else -> "Faltam ${status.remainingMl} ml"
                        }
                        Text(
                            text = subText,
                            style = MaterialTheme.typography.labelSmall,
                            color = cs.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                // Rolling odometer counter
                Column(horizontalAlignment = Alignment.End) {
                    AnimatedContent(
                        targetState = status.todayTotalMl,
                        transitionSpec = {
                            val dir = if (targetState >= initialState) 1 else -1
                            (slideInVertically(ExpressiveSprings.fastSpatial()) { dir * it / 2 } +
                                fadeIn(ExpressiveSprings.fastEffects()))
                                .togetherWith(
                                    slideOutVertically(ExpressiveSprings.fastSpatial()) { -dir * it / 2 } +
                                        fadeOut(ExpressiveSprings.fastEffects()),
                                )
                        },
                        label = "today_ml_roll",
                    ) { totalMl ->
                        Text(
                            text = formatWaterVolume(totalMl),
                            style = MaterialTheme.typography.titleLarge.tabularMono(ext.monoFont)
                                .copy(fontWeight = FontWeight.Bold),
                            color = cs.onSurface,
                        )
                    }
                    Text(
                        text = "de ${formatWaterVolume(status.settings.dailyGoalMl)}",
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                    )
                }
            }

            // One-tap expressive quick-add row
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ExpressiveWaterPill(
                    label = "+$cupMl ml",
                    accentColor = waterColor,
                    filled = true,
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onLogWater(cupMl)
                    },
                    modifier = Modifier.weight(1f),
                )
                ExpressiveWaterPill(
                    label = "+$altMl ml",
                    accentColor = waterColor,
                    filled = false,
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onLogWater(altMl)
                    },
                    modifier = Modifier.weight(1f),
                )
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .background(cs.surfaceContainerHighest.copy(alpha = 0.7f))
                        .clickable(onClick = onOpenHydration),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = RoutineIcons.ChevronRight,
                        contentDescription = "Abrir hidratação",
                        tint = cs.onSurfaceVariant,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
    }
}

/**
 * Full Hydration experience screen with an expressive living water vessel, pour ripples,
 * rising bubbles, 7-day spring rhythm chart, intake log, and reminder configuration.
 */
@OptIn(ExperimentalLayoutApi::class, ExperimentalMaterial3Api::class)
@Composable
fun HydrationScreen(
    status: HydrationStatus?,
    isLoading: Boolean,
    localNotificationUiState: LocalNotificationUiState? = null,
    onOpenDrawer: () -> Unit,
    onRefresh: () -> Unit,
    onLogWater: (Int) -> Unit,
    onDeleteLog: (String) -> Unit,
    onUpdateSettings: (UpdateHydrationSettingsRequest) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val haptics = LocalHapticFeedback.current
    val effective = status ?: HydrationStatus()

    var showSettings by remember { mutableStateOf(false) }

    PullToRefreshBox(
        isRefreshing = isLoading,
        onRefresh = onRefresh,
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding(),
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 120.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
        // 1. Header
        item(key = "hydration_header") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    TactileCircleIconButton(
                        icon = RoutineIcons.Menu,
                        contentDescription = "Abrir menu",
                        onClick = onOpenDrawer,
                    )
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = "Hidratação",
                            style = MaterialTheme.typography.headlineMedium,
                            color = cs.onSurface,
                        )
                        val nextLabel = if (localNotificationUiState != null) {
                            if (localNotificationUiState.prefs.enabled && effective.settings.enabled) {
                                localNotificationUiState.nextHydrationReminderEpochMs
                                    ?.let { formatLocalTimeFromEpochMs(it) }
                                    ?.takeIf { it.isNotBlank() }
                            } else {
                                null
                            }
                        } else {
                            effective.nextReminderAt
                                ?.let { formatLocalTime(it) }
                                ?.takeIf { it.isNotBlank() }
                        }
                        Text(
                            text = when {
                                effective.goalReached -> "Meta batida hoje"
                                !effective.settings.enabled -> "Lembretes desativados"
                                localNotificationUiState != null && !localNotificationUiState.prefs.enabled ->
                                    "Notificações locais desativadas nos Ajustes"
                                nextLabel != null -> "Próximo lembrete às $nextLabel"
                                else -> "A cada ${effective.settings.reminderIntervalMinutes} min"
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                    }
                }

                TactileCircleIconButton(
                    icon = RoutineIcons.settings(filled = showSettings),
                    contentDescription = "Configurar lembretes de água",
                    onClick = { showSettings = !showSettings },
                    tint = if (showSettings) cs.primary else cs.onSurfaceVariant,
                )
            }
        }

        // 2. Hero Living Water Vessel (M3 Expressive Motion)
        item(key = "hydration_hero_vessel") {
            HydrationFluidVesselHero(
                status = effective,
                onLogWater = { ml ->
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onLogWater(ml)
                },
            )
        }

        // 3. Expandable Reminder Settings Panel
        item(key = "hydration_settings_panel") {
            AnimatedVisibility(
                visible = showSettings,
                enter = fadeIn(ExpressiveSprings.defaultEffects()) +
                    slideInVertically(ExpressiveSprings.defaultSpatial()) { -it / 4 },
                exit = fadeOut(ExpressiveSprings.fastEffects()) +
                    slideOutVertically(ExpressiveSprings.fastSpatial()) { -it / 4 },
            ) {
                HydrationSettingsCard(
                    status = effective,
                    localNotificationsMasterDisabled = localNotificationUiState != null && !localNotificationUiState.prefs.enabled,
                    onUpdateSettings = onUpdateSettings,
                )
            }
        }

        // 4. 7-Day Rhythm Bar Chart (Spring-animated bars)
        if (effective.recentDays.isNotEmpty()) {
            item(key = "hydration_week_chart") {
                HydrationWeekRhythmCard(days = effective.recentDays)
            }
        }

        // 5. Today's Water Entries Timeline
        item(key = "hydration_log_header") {
            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Registros de hoje (${effective.todayEntries.size})",
                    style = MaterialTheme.typography.titleMedium,
                    color = cs.onSurface,
                )
                if (!showSettings) {
                    Text(
                        text = "${formatHhmm(effective.settings.activeStartMinute)}–${formatHhmm(effective.settings.activeEndMinute)} · ${effective.settings.reminderIntervalMinutes}m",
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable { showSettings = true }
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                }
            }
        }

        if (effective.todayEntries.isEmpty()) {
            item(key = "hydration_empty_logs") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = "Nenhum registro ainda hoje",
                        style = MaterialTheme.typography.titleSmall,
                        color = cs.onSurface,
                    )
                    Text(
                        text = "Toque em um dos botões acima sempre que beber um copo — o lembrete automático reinicia o intervalo automaticamente.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        } else {
            items(effective.todayEntries, key = { "water_log_${it.id}" }) { entry ->
                WaterLogRow(
                    entry = entry,
                    onDelete = { onDeleteLog(entry.id) },
                )
            }
        }
    }
    }
}

@Composable
private fun HydrationFluidVesselHero(
    status: HydrationStatus,
    onLogWater: (Int) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val haptics = LocalHapticFeedback.current

    val visualProgress = status.progressFraction.coerceIn(0f, 1f)
    val animatedLevel by animateFloatAsState(
        targetValue = visualProgress,
        animationSpec = ExpressiveSprings.slowSpatial(),
        label = "hero_water_level",
    )

    // Spatial slosh + bubble rise + milestone celebration ring
    var prevTotal by remember { mutableIntStateOf(status.todayTotalMl) }
    var prevReached by remember { mutableStateOf(status.goalReached) }
    val sloshAmp = remember { Animatable(0f) }
    val bubbleBurst = remember { Animatable(1f) }
    val celebrationPulse = remember { Animatable(0f) }

    LaunchedEffect(status.todayTotalMl, status.goalReached) {
        if (status.todayTotalMl > prevTotal) {
            launch {
                sloshAmp.snapTo(1f)
                sloshAmp.animateTo(
                    targetValue = 0f,
                    animationSpec = spring(dampingRatio = 0.42f, stiffness = 120f),
                )
            }
            launch {
                bubbleBurst.snapTo(0f)
                bubbleBurst.animateTo(
                    targetValue = 1f,
                    animationSpec = tween(durationMillis = 1250, easing = LinearEasing),
                )
            }
        }
        if (status.goalReached && !prevReached) {
            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
            launch {
                celebrationPulse.snapTo(0f)
                celebrationPulse.animateTo(
                    targetValue = 1f,
                    animationSpec = tween(durationMillis = 1100, easing = LinearEasing),
                )
            }
        }
        prevTotal = status.todayTotalMl
        prevReached = status.goalReached
    }

    // Color transitions strictly use Effects spring (damping 1.0, no bounce)
    val accentColor by animateColorAsState(
        targetValue = if (status.goalReached) ext.success else cs.primary,
        animationSpec = ExpressiveSprings.defaultEffects(),
        label = "hero_water_accent",
    )
    val secondaryWaveColor by animateColorAsState(
        targetValue = if (status.goalReached) cs.secondary else cs.secondary,
        animationSpec = ExpressiveSprings.defaultEffects(),
        label = "hero_water_secondary",
    )

    val infinite = rememberInfiniteTransition(label = "hero_water_infinite")
    val phase by infinite.animateFloat(
        initialValue = 0f,
        targetValue = (2.0 * PI).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 3200, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "hero_wave_phase",
    )

    val pct = (status.progressFraction * 100f).roundToInt()
    val vesselShape = RoundedCornerShape(RoutineRadius.XLIncreased)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(shape = RoundedCornerShape(RoutineRadius.XL), elevation = 10.dp)
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // Top status strip: streak + percentage badge
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AnimatedContent(
                targetState = status.goalReached,
                transitionSpec = {
                    (scaleIn(ExpressiveSprings.fastSpatial(), initialScale = 0.85f) +
                        fadeIn(ExpressiveSprings.fastEffects()))
                        .togetherWith(
                            scaleOut(ExpressiveSprings.fastSpatial(), targetScale = 0.85f) +
                                fadeOut(ExpressiveSprings.fastEffects()),
                        )
                },
                label = "goal_badge_morph",
            ) { reached ->
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(
                            if (reached) ext.successContainer else cs.primaryContainer.copy(alpha = 0.65f),
                        )
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(
                        imageVector = if (reached) RoutineIcons.Trophy else RoutineIcons.WaterDrop,
                        contentDescription = null,
                        tint = if (reached) ext.onSuccessContainer else cs.onPrimaryContainer,
                        modifier = Modifier.size(15.dp),
                    )
                    Text(
                        text = if (reached) "Meta batida!" else "$pct% da meta",
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont)
                            .copy(fontWeight = FontWeight.Bold),
                        color = if (reached) ext.onSuccessContainer else cs.onPrimaryContainer,
                    )
                }
            }

            if (status.currentStreakDays > 0) {
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(cs.secondaryContainer)
                        .padding(horizontal = 11.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Text(
                        text = "${status.currentStreakDays} ${if (status.currentStreakDays == 1) "dia seguido" else "dias seguidos"}",
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont)
                            .copy(fontWeight = FontWeight.SemiBold),
                        color = cs.onSecondaryContainer,
                    )
                }
            }
        }

        // Living Fluid Vessel
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(212.dp)
                .clip(vesselShape)
                .neumorphicInset(vesselShape)
                .border(
                    width = 1.dp,
                    color = accentColor.copy(alpha = if (status.goalReached) 0.45f else 0.22f),
                    shape = vesselShape,
                ),
            contentAlignment = Alignment.Center,
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val fillY = size.height * (1f - animatedLevel.coerceIn(0f, 1.03f) * 0.94f)
                val amp = (5.dp.toPx() + sloshAmp.value * 13.dp.toPx()) *
                    if (animatedLevel > 0.02f) 1f else 0f
                val wavelength = size.width * 0.85f

                if (animatedLevel > 0.005f) {
                    // Back wave layer for depth
                    val backWave = Path().apply {
                        moveTo(0f, size.height)
                        lineTo(0f, fillY)
                        var x = 0f
                        while (x <= size.width + 6f) {
                            val y = fillY +
                                sin((x / wavelength) * 2.0 * PI + phase * 0.78 + 1.8).toFloat() * (amp * 0.9f)
                            lineTo(x, y)
                            x += 6f
                        }
                        lineTo(size.width, size.height)
                        close()
                    }
                    drawPath(
                        path = backWave,
                        color = secondaryWaveColor.copy(alpha = if (ext.isDark) 0.28f else 0.24f),
                    )

                    // Front luminous wave layer
                    val frontWave = Path().apply {
                        moveTo(0f, size.height)
                        lineTo(0f, fillY)
                        var x = 0f
                        while (x <= size.width + 6f) {
                            val y = fillY +
                                sin((x / wavelength) * 2.0 * PI + phase).toFloat() * amp
                            lineTo(x, y)
                            x += 6f
                        }
                        lineTo(size.width, size.height)
                        close()
                    }
                    drawPath(
                        path = frontWave,
                        brush = Brush.verticalGradient(
                            colors = listOf(
                                accentColor.copy(alpha = if (ext.isDark) 0.52f else 0.42f),
                                accentColor.copy(alpha = if (ext.isDark) 0.24f else 0.18f),
                            ),
                            startY = fillY,
                            endY = size.height,
                        ),
                    )

                    // Specular highlight crest line on top of front wave
                    val crest = Path().apply {
                        var started = false
                        var x = 0f
                        while (x <= size.width + 6f) {
                            val y = fillY +
                                sin((x / wavelength) * 2.0 * PI + phase).toFloat() * amp
                            if (!started) {
                                moveTo(x, y)
                                started = true
                            } else {
                                lineTo(x, y)
                            }
                            x += 6f
                        }
                    }
                    drawPath(
                        path = crest,
                        color = Color.White.copy(alpha = if (ext.isDark) 0.38f else 0.55f),
                        style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round),
                    )

                    // Rising pour bubbles on drink log
                    val bProgress = bubbleBurst.value
                    if (bProgress < 0.99f) {
                        val bubbleSeeds = listOf(0.18f, 0.34f, 0.52f, 0.68f, 0.82f)
                        bubbleSeeds.forEachIndexed { idx, xFrac ->
                            val localT = (bProgress * 1.25f - idx * 0.08f).coerceIn(0f, 1f)
                            if (localT in 0.01f..0.99f) {
                                val startY = size.height - 10.dp.toPx()
                                val targetY = fillY + 12.dp.toPx()
                                if (startY > targetY) {
                                    val cy = startY - (startY - targetY) * localT
                                    val wobbleX = sin(localT * 6f + idx) * 7.dp.toPx()
                                    val radius = (3.5f + (idx % 3) * 1.8f).dp.toPx()
                                    val alpha = (1f - localT) * 0.55f
                                    drawCircle(
                                        color = Color.White.copy(alpha = alpha),
                                        radius = radius,
                                        center = Offset(size.width * xFrac + wobbleX, cy),
                                    )
                                }
                            }
                        }
                    }
                }

                // Celebration expanding ring when crossing 100%
                val cPulse = celebrationPulse.value
                if (cPulse in 0.01f..0.99f) {
                    val radius = size.minDimension * (0.25f + cPulse * 0.7f)
                    drawCircle(
                        color = ext.success.copy(alpha = (1f - cPulse) * 0.45f),
                        radius = radius,
                        center = Offset(size.width / 2f, size.height / 2f),
                        style = Stroke(width = (3.dp.toPx() * (1f - cPulse * 0.6f))),
                    )
                }
            }

            // Center readout over fluid
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
                modifier = Modifier.padding(horizontal = 20.dp),
            ) {
                AnimatedContent(
                    targetState = status.todayTotalMl,
                    transitionSpec = {
                        val dir = if (targetState >= initialState) 1 else -1
                        (slideInVertically(ExpressiveSprings.fastSpatial()) { dir * it / 2 } +
                            fadeIn(ExpressiveSprings.fastEffects()))
                            .togetherWith(
                                slideOutVertically(ExpressiveSprings.fastSpatial()) { -dir * it / 2 } +
                                    fadeOut(ExpressiveSprings.fastEffects()),
                            )
                    },
                    label = "hero_ml_odometer",
                ) { totalMl ->
                    Text(
                        text = formatWaterVolume(totalMl),
                        style = MaterialTheme.typography.displaySmall.tabularMono(ext.monoFont)
                            .copy(fontWeight = FontWeight.Bold),
                        color = cs.onSurface,
                    )
                }

                Text(
                    text = "Meta: ${formatWaterVolume(status.settings.dailyGoalMl)}",
                    style = MaterialTheme.typography.labelLarge.tabularMono(ext.monoFont),
                    color = cs.onSurface.copy(alpha = 0.78f),
                )

                Text(
                    text = hydrationMotivationCopyPt(status),
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        // Expressive Quick-Add Button Group
        val cupOptions = remember(status.settings.defaultCupMl) {
            linkedSetOf(150, status.settings.defaultCupMl, 350, 500)
                .toList()
                .sorted()
                .take(4)
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            cupOptions.forEach { ml ->
                val isDefault = ml == status.settings.defaultCupMl
                ExpressiveWaterPill(
                    label = "+$ml ml",
                    accentColor = accentColor,
                    filled = isDefault,
                    onClick = { onLogWater(ml) },
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

/**
 * M3 Expressive shape-morphing + spring-bouncing water quick-add pill.
 * Morphs from pill (24dp) to squircle (12dp) on press using `fastSpatial` spring.
 */
@Composable
fun ExpressiveWaterPill(
    label: String,
    accentColor: Color,
    filled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()

    val corner by animateDpAsState(
        targetValue = if (pressed) RoutineRadius.MD else 24.dp,
        animationSpec = ExpressiveSprings.fastSpatial(),
        label = "water_pill_corner",
    )
    val scale by animateFloatAsState(
        targetValue = if (pressed) 0.94f else 1f,
        animationSpec = ExpressiveSprings.fastSpatial(),
        label = "water_pill_scale",
    )
    val bg by animateColorAsState(
        targetValue = if (filled) accentColor else cs.surfaceContainerHighest.copy(alpha = 0.85f),
        animationSpec = ExpressiveSprings.fastEffects(),
        label = "water_pill_bg",
    )
    val fg = if (filled) {
        if (ext.isDark) Color(0xFF07162E) else Color.White
    } else {
        cs.onSurface
    }

    val shape = RoundedCornerShape(corner)
    Box(
        modifier = modifier
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .defaultMinSize(minHeight = 42.dp)
            .clip(shape)
            .background(bg, shape)
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 10.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge.tabularMono(ext.monoFont)
                .copy(fontWeight = FontWeight.Bold),
            color = fg,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun HydrationWeekRhythmCard(days: List<HydrationDaySummary>) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val hitDays = days.count { it.goalReached }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Ritmo dos últimos ${days.size} dias",
                style = MaterialTheme.typography.titleSmall,
                color = cs.onSurface,
            )
            Text(
                text = "$hitDays/${days.size} metas",
                style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                color = if (hitDays > 0) ext.success else cs.onSurfaceVariant,
            )
        }

        val maxBarMl = remember(days) {
            maxOf(
                days.maxOfOrNull { it.goalMl } ?: 2500,
                days.maxOfOrNull { it.totalMl } ?: 2500,
            ).coerceAtLeast(1)
        }
        val goalLineFraction = ((days.lastOrNull()?.goalMl ?: 2500).toFloat() / maxBarMl.toFloat())
            .coerceIn(0.1f, 1f)

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(104.dp),
        ) {
            // Subtle dashed goal reference line
            Canvas(modifier = Modifier.fillMaxSize()) {
                val y = size.height * (1f - goalLineFraction)
                drawLine(
                    color = cs.outlineVariant,
                    start = Offset(0f, y),
                    end = Offset(size.width, y),
                    strokeWidth = 1.dp.toPx(),
                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f)),
                )
            }

            Row(
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.Bottom,
            ) {
                days.forEachIndexed { idx, day ->
                    val frac = (day.totalMl.toFloat() / maxBarMl.toFloat()).coerceIn(0.04f, 1f)
                    val animFrac by animateFloatAsState(
                        targetValue = frac,
                        animationSpec = ExpressiveSprings.defaultSpatial(),
                        label = "day_bar_$idx",
                    )
                    val isToday = idx == days.lastIndex
                    val barColor = when {
                        day.goalReached -> ext.success
                        isToday -> cs.primary
                        day.totalMl > 0 -> cs.primary.copy(alpha = 0.55f)
                        else -> cs.surfaceContainerHighest
                    }

                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight(),
                        contentAlignment = Alignment.BottomCenter,
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth(0.72f)
                                .fillMaxHeight(animFrac)
                                .clip(RoundedCornerShape(topStart = 10.dp, topEnd = 10.dp, bottomStart = 6.dp, bottomEnd = 6.dp))
                                .background(barColor),
                        )
                    }
                }
            }
        }

        // Day labels (DD/MM)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            days.forEachIndexed { idx, day ->
                val isToday = idx == days.lastIndex
                val label = if (isToday) {
                    "Hoje"
                } else {
                    day.date.takeLast(2)
                }
                Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.Center) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont).copy(
                            fontWeight = if (isToday) FontWeight.Bold else FontWeight.Normal,
                        ),
                        color = if (isToday) cs.primary else cs.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

@Composable
private fun WaterLogRow(
    entry: WaterLogEntry,
    onDelete: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(RoundedCornerShape(RoutineRadius.ScheduleCard), elevation = 3.dp)
            .padding(start = 14.dp, end = 6.dp, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            modifier = Modifier.weight(1f),
        ) {
            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(CircleShape)
                    .background(cs.primary.copy(alpha = 0.14f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = RoutineIcons.WaterDrop,
                    contentDescription = null,
                    tint = cs.primary,
                    modifier = Modifier.size(16.dp),
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = "+${entry.amountMl} ml",
                    style = MaterialTheme.typography.titleSmall.tabularMono(ext.monoFont),
                    color = cs.onSurface,
                )
                val time = formatLocalTime(entry.loggedAt)
                Text(
                    text = if (!entry.note.isNullOrBlank()) "$time · ${entry.note}" else time,
                    style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                    color = cs.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        IconButton(onClick = onDelete) {
            Icon(
                imageVector = RoutineIcons.Trash,
                contentDescription = "Remover registro",
                tint = cs.onSurfaceVariant,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun HydrationSettingsCard(
    status: HydrationStatus,
    localNotificationsMasterDisabled: Boolean = false,
    onUpdateSettings: (UpdateHydrationSettingsRequest) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val s = status.settings

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(RoundedCornerShape(RoutineRadius.XL))
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text(
            text = "Configurações de lembrete",
            style = MaterialTheme.typography.titleMedium,
            color = cs.onSurface,
        )

        if (localNotificationsMasterDisabled) {
            Text(
                text = "As notificações locais estão desativadas nos Ajustes deste aparelho. Ative em Ajustes → Notificações Locais para receber avisos.",
                style = MaterialTheme.typography.bodySmall,
                color = cs.tertiary,
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text("Lembretes locais ativos", style = MaterialTheme.typography.bodyMedium, color = cs.onSurface)
                Text(
                    "Dispara uma notificação local neste aparelho quando passar o intervalo sem beber.",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                )
            }
            Spacer(Modifier.width(12.dp))
            Switch(
                checked = s.enabled,
                onCheckedChange = { onUpdateSettings(UpdateHydrationSettingsRequest(enabled = it)) },
            )
        }

        HorizontalDivider(color = ext.divider)

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text("Respeitar blocos de sono", style = MaterialTheme.typography.bodyMedium, color = cs.onSurface)
                Text(
                    "Silencia avisos enquanto houver um bloco de sono ativo na agenda.",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                )
            }
            Spacer(Modifier.width(12.dp))
            Switch(
                checked = s.respectSleepBlocks,
                onCheckedChange = {
                    onUpdateSettings(UpdateHydrationSettingsRequest(respectSleepBlocks = it))
                },
            )
        }

        HorizontalDivider(color = ext.divider)

        // Daily Goal selector
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                text = "Meta diária (${formatWaterVolume(s.dailyGoalMl)})",
                style = MaterialTheme.typography.labelLarge,
                color = cs.onSurface,
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(1500, 2000, 2500, 3000, 3500).forEach { goal ->
                    MorphingSettingChip(
                        label = formatWaterVolume(goal),
                        selected = s.dailyGoalMl == goal,
                        onClick = {
                            onUpdateSettings(UpdateHydrationSettingsRequest(dailyGoalMl = goal))
                        },
                    )
                }
            }
        }

        // Interval selector
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                text = "Intervalo entre lembretes",
                style = MaterialTheme.typography.labelLarge,
                color = cs.onSurface,
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(45, 60, 90, 120).forEach { mins ->
                    MorphingSettingChip(
                        label = "${mins} min",
                        selected = s.reminderIntervalMinutes == mins,
                        onClick = {
                            onUpdateSettings(
                                UpdateHydrationSettingsRequest(reminderIntervalMinutes = mins),
                            )
                        },
                    )
                }
            }
        }

        // Default cup selector
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                text = "Copo padrão",
                style = MaterialTheme.typography.labelLarge,
                color = cs.onSurface,
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(200, 250, 300, 350, 500).forEach { cup ->
                    MorphingSettingChip(
                        label = "$cup ml",
                        selected = s.defaultCupMl == cup,
                        onClick = {
                            onUpdateSettings(UpdateHydrationSettingsRequest(defaultCupMl = cup))
                        },
                    )
                }
            }
        }

        // Active window presets
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                text = "Janela ativa (${formatHhmm(s.activeStartMinute)} – ${formatHhmm(s.activeEndMinute)})",
                style = MaterialTheme.typography.labelLarge,
                color = cs.onSurface,
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val presets = listOf(
                    Triple("07:00–21:00", 7 * 60, 21 * 60),
                    Triple("08:00–22:00", 8 * 60, 22 * 60),
                    Triple("09:00–23:00", 9 * 60, 23 * 60),
                )
                presets.forEach { (label, startMin, endMin) ->
                    MorphingSettingChip(
                        label = label,
                        selected = s.activeStartMinute == startMin && s.activeEndMinute == endMin,
                        onClick = {
                            onUpdateSettings(
                                UpdateHydrationSettingsRequest(
                                    activeStartMinute = startMin,
                                    activeEndMinute = endMin,
                                ),
                            )
                        },
                    )
                }
            }
        }
    }
}

/**
 * M3 Expressive selectable chip: morphs corner radius between pill (20dp) and squircle (10dp)
 * when selected using `fastSpatial` spring.
 */
@Composable
private fun MorphingSettingChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val radius by animateDpAsState(
        targetValue = if (selected) 10.dp else 20.dp,
        animationSpec = ExpressiveSprings.fastSpatial(),
        label = "chip_radius",
    )
    val bg by animateColorAsState(
        targetValue = if (selected) cs.primary else cs.surfaceContainerHighest,
        animationSpec = ExpressiveSprings.fastEffects(),
        label = "chip_bg",
    )
    val fg by animateColorAsState(
        targetValue = if (selected) cs.onPrimary else cs.onSurface,
        animationSpec = ExpressiveSprings.fastEffects(),
        label = "chip_fg",
    )

    val shape = RoundedCornerShape(radius)
    Box(
        modifier = Modifier
            .clip(shape)
            .background(bg, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 13.dp, vertical = 8.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont)
                .copy(fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium),
            color = fg,
        )
    }
}

private fun formatLocalTimeFromEpochMs(epochMs: Long): String {
    val local = kotlinx.datetime.Instant.fromEpochMilliseconds(epochMs)
        .toLocalDateTime(kotlinx.datetime.TimeZone.currentSystemDefault())
    val hh = local.hour.toString().padStart(2, '0')
    val mm = local.minute.toString().padStart(2, '0')
    return "$hh:$mm"
}
