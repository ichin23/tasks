package com.pedro.routine.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.AppModule
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.tactileCard

fun appModuleIcon(module: AppModule): ImageVector = when (module) {
    AppModule.PROJECTS -> RoutineIcons.projects(filled = true)
    AppModule.HABITS -> RoutineIcons.TrendingUp
    AppModule.COURSES -> RoutineIcons.School
    AppModule.WORKOUTS -> RoutineIcons.Dumbbell
    AppModule.LISTS -> RoutineIcons.lists(filled = true)
    AppModule.HYDRATION -> RoutineIcons.WaterDrop
    AppModule.AGENT -> RoutineIcons.agent(filled = true)
}

@Composable
fun ModuleDisabledGate(
    module: AppModule,
    onEnable: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme

    Box(
        modifier = modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 20.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                .padding(horizontal = 24.dp, vertical = 28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(64.dp)
                    .clip(RoundedCornerShape(20.dp))
                    .background(cs.primaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = appModuleIcon(module),
                    contentDescription = null,
                    tint = cs.onPrimaryContainer,
                    modifier = Modifier.size(30.dp),
                )
            }

            Text(
                text = module.titlePt,
                style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.Bold),
                color = cs.onSurface,
                textAlign = TextAlign.Center,
            )

            Text(
                text = module.shortDescriptionPt,
                style = MaterialTheme.typography.bodyMedium,
                color = cs.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )

            Spacer(Modifier.height(4.dp))

            Text(
                text = "Deseja ativar essa função?",
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = cs.primary,
                textAlign = TextAlign.Center,
            )

            ExpressiveActionButton(
                onClick = onEnable,
                containerColor = cs.primary,
                contentColor = cs.onPrimary,
                contentPadding = PaddingValues(horizontal = 24.dp, vertical = 14.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Icon(
                    imageVector = RoutineIcons.Check,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp),
                )
                Text(
                    text = "Ativar função",
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                )
            }
        }
    }
}

@Composable
fun ModuleDisabledScreenShell(
    module: AppModule,
    onOpenDrawer: () -> Unit,
    onEnable: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Column(
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            TactileCircleIconButton(
                icon = RoutineIcons.Menu,
                contentDescription = "Abrir menu",
                onClick = onOpenDrawer,
            )
            Text(
                text = module.titlePt,
                style = MaterialTheme.typography.headlineSmall,
                color = cs.onSurface,
            )
        }

        ModuleDisabledGate(
            module = module,
            onEnable = onEnable,
            modifier = Modifier
                .weight(1f)
                .padding(bottom = 84.dp),
        )
    }
}
