package com.pedro.routine.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.pedro.routine.ui.DockDestination
import com.pedro.routine.ui.theme.ExpressiveSprings
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.floatingDockSurface

/**
 * Floating 3-tab pill navigation dock (`Hoje`, `Semana`, `Agente`) paired with a detached
 * high-contrast `+` quick-add button. When the active screen is a drawer area (`Planos`,
 * `Academia`, `Listas`), `selected` is `null` so all 3 pills stay neutral.
 */
@Composable
fun FloatingDockBar(
    selected: DockDestination?,
    pendingProposalCount: Int,
    onSelect: (DockDestination) -> Unit,
    onQuickAdd: () -> Unit,
    agentEnabled: Boolean = true,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    Row(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // Floating 3-tab navigation capsule
        Row(
            modifier = Modifier
                .weight(1f)
                .height(64.dp)
                .floatingDockSurface(CircleShape)
                .padding(horizontal = 6.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            DockDestination.entries.forEach { dest ->
                val isSelected = dest == selected
                val pillBg by animateColorAsState(
                    targetValue = if (isSelected) ext.pillActiveBg else Color.Transparent,
                    animationSpec = ExpressiveSprings.fastEffects(),
                    label = "dock_bg_${dest.name}",
                )
                val iconTint by animateColorAsState(
                    targetValue = if (isSelected) ext.pillActiveFg else cs.onSurfaceVariant,
                    animationSpec = ExpressiveSprings.fastEffects(),
                    label = "dock_fg_${dest.name}",
                )
                val iconVector = when (dest) {
                    DockDestination.TODAY -> RoutineIcons.today(filled = isSelected)
                    DockDestination.WEEK -> RoutineIcons.week(filled = isSelected)
                    DockDestination.AGENT -> RoutineIcons.agent(filled = isSelected)
                }

                val muted = dest == DockDestination.AGENT && !agentEnabled
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .alpha(if (muted && !isSelected) 0.55f else 1f)
                        .clip(CircleShape)
                        .background(pillBg, CircleShape)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = { onSelect(dest) },
                        ),
                    contentAlignment = Alignment.Center,
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Box {
                            Icon(
                                imageVector = iconVector,
                                contentDescription = dest.label,
                                tint = iconTint,
                                modifier = Modifier.size(20.dp),
                            )
                            if (dest == DockDestination.TODAY && pendingProposalCount > 0) {
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.TopEnd)
                                        .size(8.dp)
                                        .clip(CircleShape)
                                        .background(cs.tertiary),
                                )
                            }
                        }
                        Text(
                            text = dest.label,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontSize = 10.sp,
                                lineHeight = 12.sp,
                                fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                            ),
                            color = iconTint,
                            maxLines = 1,
                            overflow = TextOverflow.Clip,
                        )
                    }
                }
            }
        }

        // Detached circular `+` quick-add button
        val addInteraction = remember { MutableInteractionSource() }
        val addPressed by addInteraction.collectIsPressedAsState()
        val addRadius by animateDpAsState(
            targetValue = if (addPressed) 18.dp else 30.dp,
            animationSpec = ExpressiveSprings.fastSpatial(),
            label = "quick_add_radius",
        )
        val addShape = RoundedCornerShape(addRadius)

        Box(
            modifier = Modifier
                .size(58.dp)
                .shadow(
                    elevation = 14.dp,
                    shape = addShape,
                    ambientColor = ext.dockShadow,
                    spotColor = ext.dockShadow,
                )
                .clip(addShape)
                .background(ext.pillActiveBg, addShape)
                .clickable(
                    interactionSource = addInteraction,
                    indication = null,
                    onClick = onQuickAdd,
                ),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = RoutineIcons.Add,
                contentDescription = "Ação rápida",
                tint = ext.pillActiveFg,
                modifier = Modifier.size(24.dp),
            )
        }
    }
}
