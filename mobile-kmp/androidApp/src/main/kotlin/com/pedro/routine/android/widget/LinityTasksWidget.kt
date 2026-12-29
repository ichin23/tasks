package com.pedro.routine.android.widget

import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.glance.ColorFilter
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.LocalSize
import androidx.glance.action.ActionParameters
import androidx.glance.action.actionParametersOf
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetManager
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.SizeMode
import androidx.glance.appwidget.action.ActionCallback
import androidx.glance.appwidget.action.actionRunCallback
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.lazy.LazyColumn
import androidx.glance.appwidget.lazy.items
import androidx.glance.appwidget.provideContent
import androidx.glance.appwidget.state.updateAppWidgetState
import androidx.glance.background
import androidx.glance.currentState
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.state.GlanceStateDefinition
import androidx.glance.state.PreferencesGlanceStateDefinition
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.pedro.routine.android.AndroidConfigStorage
import com.pedro.routine.android.MainActivity
import com.pedro.routine.android.R
import com.pedro.routine.model.UrgencyTier
import com.pedro.routine.model.WidgetTaskItem
import com.pedro.routine.model.WidgetTaskRadarSnapshot
import com.pedro.routine.model.buildWidgetTaskRadar
import com.pedro.routine.model.nowInstant
import kotlinx.datetime.Instant
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime

private val TASK_ID_PARAM = ActionParameters.Key<String>("task_id")
private val RENDER_REVISION_KEY = longPreferencesKey("render_revision")

private data class WidgetPalette(
    val canvas: Color,
    val card: Color,
    val onSurface: Color,
    val onSurfaceVariant: Color,
    val pillActiveBg: Color,
    val pillActiveFg: Color,
    val iconButtonBg: Color,
    val overdueAccent: Color,
    val overdueWash: Color,
    val urgentAccent: Color,
    val urgentWash: Color,
    val upcomingAccent: Color,
    val upcomingWash: Color,
    val mintAccent: Color,
    val mintWash: Color,
)

private val DarkWidgetPalette = WidgetPalette(
    canvas = Color(0xFF0A0D14),
    card = Color(0xFF181F30),
    onSurface = Color(0xFFF2F5FC),
    onSurfaceVariant = Color(0xFF96A4C0),
    pillActiveBg = Color(0xFFF2F5FC),
    pillActiveFg = Color(0xFF0C111C),
    iconButtonBg = Color(0xFF1F283D),
    overdueAccent = Color(0xFFFF8A8A),
    overdueWash = Color(0xFF3A1E24),
    urgentAccent = Color(0xFFFFB46B),
    urgentWash = Color(0xFF3D2916),
    upcomingAccent = Color(0xFF6EA0FF),
    upcomingWash = Color(0xFF1A2B4C),
    mintAccent = Color(0xFF4FD8B8),
    mintWash = Color(0xFF133630),
)

private val LightWidgetPalette = WidgetPalette(
    canvas = Color(0xFFF2F6FC),
    card = Color(0xFFFFFFFF),
    onSurface = Color(0xFF121722),
    onSurfaceVariant = Color(0xFF5B6780),
    pillActiveBg = Color(0xFF121722),
    pillActiveFg = Color(0xFFFFFFFF),
    iconButtonBg = Color(0xFFE2E9F5),
    overdueAccent = Color(0xFFC72630),
    overdueWash = Color(0xFFFCE6E8),
    urgentAccent = Color(0xFFC76810),
    urgentWash = Color(0xFFFFEDD9),
    upcomingAccent = Color(0xFF2B62E0),
    upcomingWash = Color(0xFFEAF1FF),
    mintAccent = Color(0xFF0E8A74),
    mintWash = Color(0xFFDDF5EE),
)

class LinityTasksWidget : GlanceAppWidget() {
    override val sizeMode: SizeMode = SizeMode.Exact
    override val stateDefinition: GlanceStateDefinition<*> = PreferencesGlanceStateDefinition

    override suspend fun provideGlance(context: Context, id: GlanceId) {
        val appContext = context.applicationContext
        provideContent {
            // Read Glance Preferences state inside provideContent so every triggerRender()
            // recomposes with fresh cache, theme, config, and current wall-clock time even
            // while an AppWidgetSession is still active.
            val prefs = currentState<Preferences>()
            val revision = prefs[RENDER_REVISION_KEY] ?: 0L
            val config = AndroidConfigStorage(appContext).load()
            val cache = SharedPrefsWidgetCacheStore(appContext).load()
            val radar = cache.overview?.let { overview ->
                buildWidgetTaskRadar(
                    overview = overview,
                    now = nowInstant(),
                    timeZone = TimeZone.currentSystemDefault(),
                    maxItems = 20,
                )
            }
            val palette = if (config.darkTheme) DarkWidgetPalette else LightWidgetPalette

            LinityTasksWidgetContent(
                context = appContext,
                renderRevision = revision,
                isConfigured = config.isConfigured,
                cache = cache,
                radar = radar,
                palette = palette,
            )
        }
    }

    companion object {
        suspend fun triggerRender(context: Context) {
            val appContext = context.applicationContext
            val manager = GlanceAppWidgetManager(appContext)
            val widget = LinityTasksWidget()
            val glanceIds = manager.getGlanceIds(LinityTasksWidget::class.java)
            for (glanceId in glanceIds) {
                updateAppWidgetState(appContext, PreferencesGlanceStateDefinition, glanceId) { prefs ->
                    prefs.toMutablePreferences().apply {
                        this[RENDER_REVISION_KEY] = (this[RENDER_REVISION_KEY] ?: 0L) + 1L
                    }
                }
                widget.update(appContext, glanceId)
            }
        }
    }
}

@Composable
private fun LinityTasksWidgetContent(
    context: Context,
    @Suppress("UNUSED_PARAMETER") renderRevision: Long,
    isConfigured: Boolean,
    cache: WidgetCacheState,
    radar: WidgetTaskRadarSnapshot?,
    palette: WidgetPalette,
) {
    val size = LocalSize.current
    val isCompactHeight = size.height < 150.dp
    val isNarrowWidth = size.width < 230.dp

    val openAppIntent = Intent(context, MainActivity::class.java).apply {
        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
    }
    val quickAddIntent = Intent(context, MainActivity::class.java).apply {
        putExtra(MainActivity.EXTRA_OPEN_QUICK_ADD, true)
        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
    }

    Column(
        modifier = GlanceModifier
            .fillMaxSize()
            .background(palette.canvas)
            .cornerRadius(22.dp)
            .padding(
                horizontal = 12.dp,
                vertical = if (isCompactHeight) 10.dp else 12.dp,
            ),
    ) {
        HeaderBar(
            context = context,
            radar = radar,
            isConfigured = isConfigured,
            isNarrowWidth = isNarrowWidth,
            palette = palette,
            openAppIntent = openAppIntent,
            quickAddIntent = quickAddIntent,
        )

        Spacer(modifier = GlanceModifier.height(if (isCompactHeight) 6.dp else 8.dp))

        when {
            !isConfigured -> {
                StatusCard(
                    modifier = GlanceModifier.defaultWeight().fillMaxWidth(),
                    isCompactHeight = isCompactHeight,
                    title = "Configure o servidor na Linity",
                    subtitle = "Toque para conectar sua agenda e tarefas",
                    actionLabel = "Abrir Linity",
                    accentColor = palette.upcomingAccent,
                    accentWash = palette.upcomingWash,
                    palette = palette,
                    onClick = actionStartActivity(openAppIntent),
                )
            }

            radar == null && cache.isOffline -> {
                StatusCard(
                    modifier = GlanceModifier.defaultWeight().fillMaxWidth(),
                    isCompactHeight = isCompactHeight,
                    title = "Sem conexão com o servidor",
                    subtitle = "Verifique o Tailscale ou a rede e tente novamente",
                    actionLabel = "Tentar novamente",
                    accentColor = palette.urgentAccent,
                    accentWash = palette.urgentWash,
                    palette = palette,
                    onClick = actionRunCallback<RefreshTasksWidgetAction>(),
                )
            }

            radar == null -> {
                StatusCard(
                    modifier = GlanceModifier.defaultWeight().fillMaxWidth(),
                    isCompactHeight = isCompactHeight,
                    title = "Pronto para sincronizar",
                    subtitle = "Toque abaixo para buscar suas tarefas",
                    actionLabel = "Atualizar agora",
                    accentColor = palette.upcomingAccent,
                    accentWash = palette.upcomingWash,
                    palette = palette,
                    onClick = actionRunCallback<RefreshTasksWidgetAction>(),
                )
            }

            radar.items.isEmpty() -> {
                StatusCard(
                    modifier = GlanceModifier.defaultWeight().fillMaxWidth(),
                    isCompactHeight = isCompactHeight,
                    title = "Tudo em dia!",
                    subtitle = "Nenhuma tarefa pendente no momento.",
                    actionLabel = "+ Nova tarefa",
                    accentColor = palette.mintAccent,
                    accentWash = palette.mintWash,
                    palette = palette,
                    onClick = actionStartActivity(quickAddIntent),
                )
            }

            else -> {
                LazyColumn(
                    modifier = GlanceModifier
                        .defaultWeight()
                        .fillMaxWidth(),
                ) {
                    items(radar.items, itemId = { it.taskId.hashCode().toLong() }) { item ->
                        Box(
                            modifier = GlanceModifier
                                .fillMaxWidth()
                                .padding(bottom = if (isCompactHeight) 5.dp else 6.dp),
                        ) {
                            TaskRowCard(
                                context = context,
                                item = item,
                                isCompactHeight = isCompactHeight,
                                isNarrowWidth = isNarrowWidth,
                                palette = palette,
                                openAppIntent = openAppIntent,
                            )
                        }
                    }
                }
            }
        }

        val footerMessage = when {
            !cache.lastError.isNullOrBlank() -> cache.lastError
            cache.isOffline && cache.overview != null -> formatOfflineFooter(cache.lastSyncedEpochMs)
            else -> null
        }
        if (footerMessage != null) {
            val footerColor = if (!cache.lastError.isNullOrBlank()) palette.overdueAccent else palette.onSurfaceVariant
            Spacer(modifier = GlanceModifier.height(4.dp))
            Text(
                text = footerMessage,
                maxLines = 1,
                style = TextStyle(
                    color = ColorProvider(footerColor),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                ),
            )
        }
    }
}

@Composable
private fun HeaderBar(
    context: Context,
    radar: WidgetTaskRadarSnapshot?,
    isConfigured: Boolean,
    isNarrowWidth: Boolean,
    palette: WidgetPalette,
    openAppIntent: Intent,
    quickAddIntent: Intent,
) {
    val summaryColor = when {
        radar == null -> palette.onSurfaceVariant
        radar.overdueCount > 0 -> palette.overdueAccent
        radar.urgentCount > 0 -> palette.urgentAccent
        radar.totalPendingCount == 0 -> palette.mintAccent
        else -> palette.onSurfaceVariant
    }

    Row(
        modifier = GlanceModifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = GlanceModifier
                .defaultWeight()
                .clickable(actionStartActivity(openAppIntent)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Image(
                provider = ImageProvider(R.drawable.ic_linity_mark),
                contentDescription = context.getString(R.string.app_name),
                modifier = GlanceModifier.size(20.dp),
            )
            Spacer(modifier = GlanceModifier.width(7.dp))
            if (!isNarrowWidth) {
                Text(
                    text = context.getString(R.string.app_name),
                    maxLines = 1,
                    style = TextStyle(
                        color = ColorProvider(palette.onSurface),
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                    ),
                )
                Spacer(modifier = GlanceModifier.width(8.dp))
            }
            if (isConfigured && radar != null) {
                Text(
                    text = radar.headerStatusText,
                    maxLines = 1,
                    style = TextStyle(
                        color = ColorProvider(summaryColor),
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                    ),
                )
            }
        }

        if (isConfigured) {
            Box(
                modifier = GlanceModifier
                    .size(30.dp)
                    .background(palette.iconButtonBg)
                    .cornerRadius(15.dp)
                    .clickable(actionRunCallback<RefreshTasksWidgetAction>()),
                contentAlignment = Alignment.Center,
            ) {
                Image(
                    provider = ImageProvider(R.drawable.ic_widget_refresh),
                    contentDescription = context.getString(R.string.widget_refresh_cd),
                    colorFilter = ColorFilter.tint(ColorProvider(palette.onSurfaceVariant)),
                    modifier = GlanceModifier.size(16.dp),
                )
            }
            Spacer(modifier = GlanceModifier.width(6.dp))
            Box(
                modifier = GlanceModifier
                    .size(30.dp)
                    .background(palette.pillActiveBg)
                    .cornerRadius(15.dp)
                    .clickable(actionStartActivity(quickAddIntent)),
                contentAlignment = Alignment.Center,
            ) {
                Image(
                    provider = ImageProvider(R.drawable.ic_widget_add),
                    contentDescription = context.getString(R.string.widget_add_cd),
                    colorFilter = ColorFilter.tint(ColorProvider(palette.pillActiveFg)),
                    modifier = GlanceModifier.size(17.dp),
                )
            }
        }
    }
}

@Composable
private fun TaskRowCard(
    context: Context,
    item: WidgetTaskItem,
    isCompactHeight: Boolean,
    isNarrowWidth: Boolean,
    palette: WidgetPalette,
    openAppIntent: Intent,
) {
    val accentColor = when (item.urgencyTier) {
        UrgencyTier.OVERDUE -> palette.overdueAccent
        UrgencyTier.URGENT -> palette.urgentAccent
        UrgencyTier.UPCOMING -> palette.upcomingAccent
    }
    val badgeBg = when (item.urgencyTier) {
        UrgencyTier.OVERDUE -> palette.overdueWash
        UrgencyTier.URGENT -> palette.urgentWash
        UrgencyTier.UPCOMING -> palette.upcomingWash
    }

    Row(
        modifier = GlanceModifier
            .fillMaxWidth()
            .background(palette.card)
            .cornerRadius(14.dp)
            .padding(
                start = 8.dp,
                end = 10.dp,
                top = if (isCompactHeight) 7.dp else 9.dp,
                bottom = if (isCompactHeight) 7.dp else 9.dp,
            ),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = GlanceModifier
                .width(4.dp)
                .height(if (isCompactHeight) 28.dp else 34.dp)
                .background(accentColor)
                .cornerRadius(4.dp),
        ) {}

        Spacer(modifier = GlanceModifier.width(6.dp))

        Box(
            modifier = GlanceModifier
                .size(30.dp)
                .clickable(
                    actionRunCallback<CompleteTaskWidgetAction>(
                        actionParametersOf(TASK_ID_PARAM to item.taskId),
                    ),
                ),
            contentAlignment = Alignment.Center,
        ) {
            Image(
                provider = ImageProvider(R.drawable.ic_widget_check_unchecked),
                contentDescription = context.getString(R.string.widget_complete_cd),
                colorFilter = ColorFilter.tint(ColorProvider(accentColor)),
                modifier = GlanceModifier.size(19.dp),
            )
        }

        Spacer(modifier = GlanceModifier.width(6.dp))

        Column(
            modifier = GlanceModifier
                .defaultWeight()
                .clickable(actionStartActivity(openAppIntent)),
        ) {
            Text(
                text = item.title,
                maxLines = if (isCompactHeight) 1 else 2,
                style = TextStyle(
                    color = ColorProvider(palette.onSurface),
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                ),
            )
            val secondaryLine = when {
                isNarrowWidth && !item.badgeText.isNullOrBlank() -> item.badgeText!!
                item.subtitle.isNotBlank() -> item.subtitle
                else -> null
            }
            if (secondaryLine != null) {
                Text(
                    text = secondaryLine,
                    maxLines = 1,
                    style = TextStyle(
                        color = ColorProvider(
                            if (isNarrowWidth && !item.badgeText.isNullOrBlank()) accentColor else palette.onSurfaceVariant,
                        ),
                        fontSize = 11.sp,
                    ),
                )
            }
        }

        if (!isNarrowWidth && !item.badgeText.isNullOrBlank()) {
            Spacer(modifier = GlanceModifier.width(6.dp))
            Box(
                modifier = GlanceModifier
                    .background(badgeBg)
                    .cornerRadius(8.dp)
                    .padding(horizontal = 7.dp, vertical = 3.dp)
                    .clickable(actionStartActivity(openAppIntent)),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = item.badgeText!!,
                    maxLines = 1,
                    style = TextStyle(
                        color = ColorProvider(accentColor),
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                    ),
                )
            }
        }
    }
}

@Composable
private fun StatusCard(
    modifier: GlanceModifier,
    isCompactHeight: Boolean,
    title: String,
    subtitle: String,
    actionLabel: String,
    accentColor: Color,
    accentWash: Color,
    palette: WidgetPalette,
    onClick: androidx.glance.action.Action,
) {
    Column(
        modifier = modifier
            .background(palette.card)
            .cornerRadius(16.dp)
            .padding(horizontal = 14.dp, vertical = if (isCompactHeight) 8.dp else 14.dp)
            .clickable(onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = title,
            maxLines = 1,
            style = TextStyle(
                color = ColorProvider(palette.onSurface),
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
            ),
        )
        if (!isCompactHeight) {
            Spacer(modifier = GlanceModifier.height(4.dp))
            Text(
                text = subtitle,
                maxLines = 2,
                style = TextStyle(
                    color = ColorProvider(palette.onSurfaceVariant),
                    fontSize = 12.sp,
                ),
            )
        }
        Spacer(modifier = GlanceModifier.height(if (isCompactHeight) 6.dp else 10.dp))
        Box(
            modifier = GlanceModifier
                .background(accentWash)
                .cornerRadius(10.dp)
                .padding(horizontal = 12.dp, vertical = if (isCompactHeight) 4.dp else 6.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = actionLabel,
                maxLines = 1,
                style = TextStyle(
                    color = ColorProvider(accentColor),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                ),
            )
        }
    }
}

private fun formatOfflineFooter(lastSyncedEpochMs: Long?): String {
    if (lastSyncedEpochMs == null || lastSyncedEpochMs <= 0L) return "Offline"
    val local = Instant.fromEpochMilliseconds(lastSyncedEpochMs)
        .toLocalDateTime(TimeZone.currentSystemDefault())
    val hh = local.hour.toString().padStart(2, '0')
    val mm = local.minute.toString().padStart(2, '0')
    return "Offline · atualizado $hh:$mm"
}

class RefreshTasksWidgetAction : ActionCallback {
    override suspend fun onAction(
        context: Context,
        glanceId: GlanceId,
        parameters: ActionParameters,
    ) {
        val appContext = context.applicationContext
        LinityWidgetRuntime.refresh(appContext) {
            LinityTasksWidget.triggerRender(appContext)
        }
    }
}

class CompleteTaskWidgetAction : ActionCallback {
    override suspend fun onAction(
        context: Context,
        glanceId: GlanceId,
        parameters: ActionParameters,
    ) {
        val taskId = parameters[TASK_ID_PARAM]?.takeIf { it.isNotBlank() } ?: return
        val appContext = context.applicationContext
        LinityWidgetRuntime.completeTask(appContext, taskId) {
            LinityTasksWidget.triggerRender(appContext)
        }
    }
}

class LinityWidgetRefreshWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {
    override suspend fun doWork(): Result {
        LinityWidgetRuntime.refresh(applicationContext) {
            LinityTasksWidget.triggerRender(applicationContext)
        }
        return Result.success()
    }
}

class LinityTasksWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = LinityTasksWidget()

    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        // super.onUpdate owns BroadcastReceiver.goAsync() for Glance; never call goAsync() again here.
        super.onUpdate(context, appWidgetManager, appWidgetIds)
        val request = OneTimeWorkRequestBuilder<LinityWidgetRefreshWorker>().build()
        WorkManager.getInstance(context.applicationContext)
            .enqueueUniqueWork(UNIQUE_REFRESH_WORK, ExistingWorkPolicy.KEEP, request)
    }

    companion object {
        private const val UNIQUE_REFRESH_WORK = "linity_widget_refresh"
    }
}
