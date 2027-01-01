package com.pedro.routine.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

/**
 * Geometric Material-Symbols-Rounded-style vector icon set (24dp viewport, 1.9dp stroke).
 * Navigation destinations have both filled (selected) and outlined (unselected) variants
 * per M3 Expressive accessibility rules.
 */
object RoutineIcons {

    private fun icon(
        name: String,
        block: ImageVector.Builder.() -> Unit,
    ): ImageVector = ImageVector.Builder(
        name = name,
        defaultWidth = 24.dp,
        defaultHeight = 24.dp,
        viewportWidth = 24f,
        viewportHeight = 24f,
    ).apply(block).build()

    private val stroke = SolidColor(Color.Black)

    fun today(filled: Boolean): ImageVector = icon(if (filled) "TodayFilled" else "Today") {
        if (filled) {
            path(fill = stroke, pathFillType = PathFillType.EvenOdd) {
                moveTo(5f, 4f)
                horizontalLineTo(19f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
                verticalLineTo(19f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, 2f)
                horizontalLineTo(5f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, -2f)
                verticalLineTo(6f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, -2f)
                close()
                moveTo(8f, 12.5f)
                horizontalLineTo(13f)
                verticalLineTo(17.5f)
                horizontalLineTo(8f)
                close()
            }
        } else {
            path(
                stroke = stroke,
                strokeLineWidth = 1.9f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            ) {
                moveTo(5f, 5f)
                horizontalLineTo(19f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
                verticalLineTo(18f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, 2f)
                horizontalLineTo(5f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, -2f)
                verticalLineTo(7f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, -2f)
                close()
                moveTo(3f, 9.5f)
                horizontalLineTo(21f)
                moveTo(8f, 3f)
                verticalLineTo(6f)
                moveTo(16f, 3f)
                verticalLineTo(6f)
            }
            path(fill = stroke) {
                moveTo(7.5f, 12.5f)
                horizontalLineTo(11.5f)
                verticalLineTo(16.5f)
                horizontalLineTo(7.5f)
                close()
            }
        }
    }

    fun week(filled: Boolean): ImageVector = icon(if (filled) "WeekFilled" else "Week") {
        if (filled) {
            path(fill = stroke) {
                moveTo(3f, 5f)
                horizontalLineTo(7.5f)
                verticalLineTo(19f)
                horizontalLineTo(3f)
                close()
                moveTo(9.75f, 5f)
                horizontalLineTo(14.25f)
                verticalLineTo(19f)
                horizontalLineTo(9.75f)
                close()
                moveTo(16.5f, 5f)
                horizontalLineTo(21f)
                verticalLineTo(19f)
                horizontalLineTo(16.5f)
                close()
            }
        } else {
            path(
                stroke = stroke,
                strokeLineWidth = 1.9f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            ) {
                moveTo(4f, 5f)
                horizontalLineTo(20f)
                arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, 1.5f)
                verticalLineTo(17.5f)
                arcToRelative(1.5f, 1.5f, 0f, false, true, -1.5f, 1.5f)
                horizontalLineTo(4f)
                arcToRelative(1.5f, 1.5f, 0f, false, true, -1.5f, -1.5f)
                verticalLineTo(6.5f)
                arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, -1.5f)
                close()
                moveTo(9.5f, 5f)
                verticalLineTo(19f)
                moveTo(14.5f, 5f)
                verticalLineTo(19f)
            }
        }
    }

    fun projects(filled: Boolean): ImageVector = icon(if (filled) "ProjectsFilled" else "Projects") {
        if (filled) {
            path(fill = stroke) {
                moveTo(3f, 6.5f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, -2f)
                horizontalLineTo(9.5f)
                lineTo(11.5f, 7f)
                horizontalLineTo(19f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
                verticalLineTo(17.5f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, 2f)
                horizontalLineTo(5f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, -2f)
                close()
            }
        } else {
            path(
                stroke = stroke,
                strokeLineWidth = 1.9f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            ) {
                moveTo(3f, 6.5f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, -2f)
                horizontalLineTo(9.5f)
                lineTo(11.5f, 7f)
                horizontalLineTo(19f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
                verticalLineTo(17.5f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, 2f)
                horizontalLineTo(5f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, -2f)
                close()
            }
        }
    }

    fun agent(filled: Boolean): ImageVector = icon(if (filled) "AgentFilled" else "Agent") {
        if (filled) {
            path(fill = stroke) {
                moveTo(12f, 2.5f)
                lineTo(14.6f, 9.4f)
                lineTo(21.5f, 12f)
                lineTo(14.6f, 14.6f)
                lineTo(12f, 21.5f)
                lineTo(9.4f, 14.6f)
                lineTo(2.5f, 12f)
                lineTo(9.4f, 9.4f)
                close()
            }
        } else {
            path(
                stroke = stroke,
                strokeLineWidth = 1.9f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            ) {
                moveTo(12f, 3f)
                lineTo(14.4f, 9.6f)
                lineTo(21f, 12f)
                lineTo(14.4f, 14.4f)
                lineTo(12f, 21f)
                lineTo(9.6f, 14.4f)
                lineTo(3f, 12f)
                lineTo(9.6f, 9.6f)
                close()
            }
        }
    }

    fun settings(filled: Boolean): ImageVector = icon(if (filled) "SettingsFilled" else "Settings") {
        path(
            stroke = stroke,
            strokeLineWidth = if (filled) 2.2f else 1.85f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(4f, 7f)
            horizontalLineTo(20f)
            moveTo(4f, 12f)
            horizontalLineTo(20f)
            moveTo(4f, 17f)
            horizontalLineTo(20f)
        }
        path(fill = stroke) {
            moveTo(8f, 7f)
            moveToRelative(-2.3f, 0f)
            arcToRelative(2.3f, 2.3f, 0f, true, true, 4.6f, 0f)
            arcToRelative(2.3f, 2.3f, 0f, true, true, -4.6f, 0f)
            moveTo(16f, 12f)
            moveToRelative(-2.3f, 0f)
            arcToRelative(2.3f, 2.3f, 0f, true, true, 4.6f, 0f)
            arcToRelative(2.3f, 2.3f, 0f, true, true, -4.6f, 0f)
            moveTo(10f, 17f)
            moveToRelative(-2.3f, 0f)
            arcToRelative(2.3f, 2.3f, 0f, true, true, 4.6f, 0f)
            arcToRelative(2.3f, 2.3f, 0f, true, true, -4.6f, 0f)
        }
    }

    val Send: ImageVector = icon("Send") {
        path(fill = stroke) {
            moveTo(3.5f, 20.5f)
            lineTo(21f, 12f)
            lineTo(3.5f, 3.5f)
            lineTo(3.5f, 10.2f)
            lineTo(15f, 12f)
            lineTo(3.5f, 13.8f)
            close()
        }
    }

    val Add: ImageVector = icon("Add") {
        path(stroke = stroke, strokeLineWidth = 2.1f, strokeLineCap = StrokeCap.Round) {
            moveTo(12f, 5f)
            verticalLineTo(19f)
            moveTo(5f, 12f)
            horizontalLineTo(19f)
        }
    }

    val Check: ImageVector = icon("Check") {
        path(
            stroke = stroke,
            strokeLineWidth = 2.2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(5f, 12.5f)
            lineTo(9.5f, 17f)
            lineTo(19f, 7.5f)
        }
    }

    val Close: ImageVector = icon("Close") {
        path(stroke = stroke, strokeLineWidth = 2.1f, strokeLineCap = StrokeCap.Round) {
            moveTo(6f, 6f)
            lineTo(18f, 18f)
            moveTo(18f, 6f)
            lineTo(6f, 18f)
        }
    }

    val Undo: ImageVector = icon("Undo") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(9f, 7f)
            lineTo(4f, 11.5f)
            lineTo(9f, 16f)
            moveTo(5f, 11.5f)
            horizontalLineTo(15f)
            arcToRelative(4.5f, 4.5f, 0f, false, true, 0f, 9f)
            horizontalLineTo(12f)
        }
    }

    val Refresh: ImageVector = icon("Refresh") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(19.5f, 12f)
            arcToRelative(7.5f, 7.5f, 0f, true, true, -2.2f, -5.3f)
            moveTo(19.5f, 4.5f)
            verticalLineTo(9f)
            horizontalLineTo(15f)
        }
    }

    fun lock(locked: Boolean): ImageVector = icon(if (locked) "Locked" else "Unlocked") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(6f, 11f)
            horizontalLineTo(18f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, 1.5f)
            verticalLineTo(18.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, -1.5f, 1.5f)
            horizontalLineTo(6f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, -1.5f, -1.5f)
            verticalLineTo(12.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, -1.5f)
            close()
            if (locked) {
                moveTo(8.5f, 11f)
                verticalLineTo(8f)
                arcToRelative(3.5f, 3.5f, 0f, false, true, 7f, 0f)
                verticalLineTo(11f)
            } else {
                moveTo(8.5f, 11f)
                verticalLineTo(8f)
                arcToRelative(3.5f, 3.5f, 0f, false, true, 6.7f, -1.3f)
            }
        }
    }

    val Upload: ImageVector = icon("Upload") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(12f, 15.5f)
            verticalLineTo(5f)
            moveTo(8f, 9f)
            lineTo(12f, 5f)
            lineTo(16f, 9f)
            moveTo(4.5f, 16.5f)
            verticalLineTo(18.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, false, 1.5f, 1.5f)
            horizontalLineTo(18f)
            arcToRelative(1.5f, 1.5f, 0f, false, false, 1.5f, -1.5f)
            verticalLineTo(16.5f)
        }
    }

    val ChevronLeft: ImageVector = icon("ChevronLeft") {
        path(
            stroke = stroke,
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(14.5f, 6.5f)
            lineTo(9f, 12f)
            lineTo(14.5f, 17.5f)
        }
    }

    val ChevronRight: ImageVector = icon("ChevronRight") {
        path(
            stroke = stroke,
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(9.5f, 6.5f)
            lineTo(15f, 12f)
            lineTo(9.5f, 17.5f)
        }
    }

    val Clock: ImageVector = icon("Clock") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(12f, 3.5f)
            arcToRelative(8.5f, 8.5f, 0f, true, true, 0f, 17f)
            arcToRelative(8.5f, 8.5f, 0f, true, true, 0f, -17f)
            moveTo(12f, 7.5f)
            verticalLineTo(12f)
            lineTo(15f, 14f)
        }
    }

    val Warning: ImageVector = icon("Warning") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(12f, 4f)
            lineTo(20.5f, 19f)
            horizontalLineTo(3.5f)
            close()
            moveTo(12f, 10f)
            verticalLineTo(13.5f)
            moveTo(12f, 16.5f)
            horizontalLineTo(12.01f)
        }
    }

    val School: ImageVector = icon("School") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(2.5f, 9.5f)
            lineTo(12f, 5f)
            lineTo(21.5f, 9.5f)
            lineTo(12f, 14f)
            close()
            moveTo(6f, 11.5f)
            verticalLineTo(16.5f)
            curveTo(8.5f, 18.5f, 15.5f, 18.5f, 18f, 16.5f)
            verticalLineTo(11.5f)
        }
    }

    val Play: ImageVector = icon("Play") {
        path(fill = stroke) {
            moveTo(7.5f, 5.2f)
            lineTo(19f, 12f)
            lineTo(7.5f, 18.8f)
            close()
        }
    }

    val Pause: ImageVector = icon("Pause") {
        path(fill = stroke) {
            moveTo(6.5f, 5.5f)
            horizontalLineTo(10.2f)
            verticalLineTo(18.5f)
            horizontalLineTo(6.5f)
            close()
            moveTo(13.8f, 5.5f)
            horizontalLineTo(17.5f)
            verticalLineTo(18.5f)
            horizontalLineTo(13.8f)
            close()
        }
    }

    val Focus: ImageVector = icon("Focus") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(12f, 4.5f)
            arcToRelative(7.5f, 7.5f, 0f, true, true, 0f, 15f)
            arcToRelative(7.5f, 7.5f, 0f, true, true, 0f, -15f)
            moveTo(12f, 8.5f)
            verticalLineTo(12f)
            lineTo(14.5f, 13.8f)
            moveTo(9.5f, 2.2f)
            horizontalLineTo(14.5f)
        }
    }

    val Grid: ImageVector = icon("Grid") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(4f, 5f)
            horizontalLineTo(20f)
            moveTo(4f, 10f)
            horizontalLineTo(20f)
            moveTo(4f, 15f)
            horizontalLineTo(20f)
            moveTo(4f, 20f)
            horizontalLineTo(20f)
            moveTo(9f, 5f)
            verticalLineTo(20f)
        }
    }

    val ListView: ImageVector = icon("ListView") {
        path(
            stroke = stroke,
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(8f, 6.5f)
            horizontalLineTo(20f)
            moveTo(8f, 12f)
            horizontalLineTo(20f)
            moveTo(8f, 17.5f)
            horizontalLineTo(20f)
            moveTo(4f, 6.5f)
            horizontalLineTo(4.01f)
            moveTo(4f, 12f)
            horizontalLineTo(4.01f)
            moveTo(4f, 17.5f)
            horizontalLineTo(4.01f)
        }
    }

    val Back: ImageVector = icon("Back") {
        path(
            stroke = stroke,
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(19f, 12f)
            horizontalLineTo(5.5f)
            moveTo(11f, 6.5f)
            lineTo(5.5f, 12f)
            lineTo(11f, 17.5f)
        }
    }

    val Sun: ImageVector = icon("Sun") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
        ) {
            moveTo(12f, 8f)
            arcToRelative(4f, 4f, 0f, true, true, 0f, 8f)
            arcToRelative(4f, 4f, 0f, true, true, 0f, -8f)
            moveTo(12f, 2.5f)
            verticalLineTo(4.5f)
            moveTo(12f, 19.5f)
            verticalLineTo(21.5f)
            moveTo(4.5f, 12f)
            horizontalLineTo(2.5f)
            moveTo(21.5f, 12f)
            horizontalLineTo(19.5f)
            moveTo(6.3f, 6.3f)
            lineTo(4.9f, 4.9f)
            moveTo(19.1f, 19.1f)
            lineTo(17.7f, 17.7f)
            moveTo(17.7f, 6.3f)
            lineTo(19.1f, 4.9f)
            moveTo(4.9f, 19.1f)
            lineTo(6.3f, 17.7f)
        }
    }

    val Moon: ImageVector = icon("Moon") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(19.5f, 14.5f)
            arcToRelative(7.5f, 7.5f, 0f, true, true, -10f, -10f)
            arcToRelative(6f, 6f, 0f, false, false, 10f, 10f)
            close()
        }
    }

    val Dumbbell: ImageVector = icon("Dumbbell") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(6.5f, 7f)
            verticalLineTo(17f)
            moveTo(17.5f, 7f)
            verticalLineTo(17f)
            moveTo(3.5f, 9f)
            verticalLineTo(15f)
            moveTo(20.5f, 9f)
            verticalLineTo(15f)
            moveTo(6.5f, 12f)
            horizontalLineTo(17.5f)
            moveTo(3.5f, 12f)
            horizontalLineTo(6.5f)
            moveTo(17.5f, 12f)
            horizontalLineTo(20.5f)
        }
    }

    val VideoPlay: ImageVector = icon("VideoPlay") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(4f, 6.5f)
            horizontalLineTo(20f)
            arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
            verticalLineTo(15.5f)
            arcToRelative(2f, 2f, 0f, false, true, -2f, 2f)
            horizontalLineTo(4f)
            arcToRelative(2f, 2f, 0f, false, true, -2f, -2f)
            verticalLineTo(8.5f)
            arcToRelative(2f, 2f, 0f, false, true, 2f, -2f)
            close()
            moveTo(10f, 9.5f)
            lineTo(15f, 12f)
            lineTo(10f, 14.5f)
            close()
        }
    }

    val TrendingUp: ImageVector = icon("TrendingUp") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(3.5f, 16.5f)
            lineTo(9.5f, 10.5f)
            lineTo(13.5f, 14.5f)
            lineTo(20.5f, 7.5f)
            moveTo(15.5f, 7.5f)
            horizontalLineTo(20.5f)
            verticalLineTo(12.5f)
        }
    }

    val SkipNext: ImageVector = icon("SkipNext") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(6f, 6.5f)
            lineTo(14.5f, 12f)
            lineTo(6f, 17.5f)
            close()
            moveTo(18f, 6.5f)
            verticalLineTo(17.5f)
        }
    }

    val DeferClock: ImageVector = icon("DeferClock") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(12f, 4f)
            arcToRelative(8f, 8f, 0f, true, true, -5.66f, 2.34f)
            moveTo(12f, 8f)
            verticalLineTo(12f)
            lineTo(15f, 13.5f)
            moveTo(4f, 6.5f)
            horizontalLineTo(7.5f)
            verticalLineTo(3f)
        }
    }

    val Trophy: ImageVector = icon("Trophy") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(7f, 4.5f)
            horizontalLineTo(17f)
            verticalLineTo(10f)
            arcToRelative(5f, 5f, 0f, false, true, -10f, 0f)
            close()
            moveTo(7f, 6.5f)
            horizontalLineTo(4f)
            verticalLineTo(9f)
            arcToRelative(3f, 3f, 0f, false, false, 3f, 3f)
            moveTo(17f, 6.5f)
            horizontalLineTo(20f)
            verticalLineTo(9f)
            arcToRelative(3f, 3f, 0f, false, true, -3f, 3f)
            moveTo(12f, 15f)
            verticalLineTo(19.5f)
            moveTo(8.5f, 19.5f)
            horizontalLineTo(15.5f)
        }
    }

    val MinimizeDown: ImageVector = icon("MinimizeDown") {
        path(
            stroke = stroke,
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(6f, 9f)
            lineTo(12f, 15f)
            lineTo(18f, 9f)
        }
    }

    val Trash: ImageVector = icon("Trash") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(4.5f, 6.5f)
            horizontalLineTo(19.5f)
            moveTo(9f, 6.5f)
            verticalLineTo(4.5f)
            horizontalLineTo(15f)
            verticalLineTo(6.5f)
            moveTo(6.5f, 6.5f)
            lineTo(7.5f, 19.5f)
            horizontalLineTo(16.5f)
            lineTo(17.5f, 6.5f)
            moveTo(10f, 10.5f)
            verticalLineTo(16f)
            moveTo(14f, 10.5f)
            verticalLineTo(16f)
        }
    }

    val Menu: ImageVector = icon("Menu") {
        path(
            stroke = stroke,
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(4.5f, 7f)
            horizontalLineTo(19.5f)
            moveTo(4.5f, 12f)
            horizontalLineTo(15.5f)
            moveTo(4.5f, 17f)
            horizontalLineTo(19.5f)
        }
    }

    fun lists(filled: Boolean): ImageVector = icon(if (filled) "ListsFilled" else "Lists") {
        if (filled) {
            path(fill = stroke) {
                moveTo(6f, 4f)
                horizontalLineTo(18f)
                arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, 1.5f)
                verticalLineTo(20.5f)
                lineTo(12f, 16.5f)
                lineTo(4.5f, 20.5f)
                verticalLineTo(5.5f)
                arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, -1.5f)
                close()
            }
        } else {
            path(
                stroke = stroke,
                strokeLineWidth = 1.9f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            ) {
                moveTo(6.5f, 4.5f)
                horizontalLineTo(17.5f)
                arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, 1.5f)
                verticalLineTo(20f)
                lineTo(12f, 16f)
                lineTo(5f, 20f)
                verticalLineTo(6f)
                arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, -1.5f)
                close()
            }
        }
    }

    val ReadBook: ImageVector = icon("ReadBook") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(3.5f, 6f)
            arcToRelative(2.5f, 2.5f, 0f, false, true, 2.5f, -1f)
            horizontalLineTo(9.5f)
            arcToRelative(2.5f, 2.5f, 0f, false, true, 2.5f, 2.5f)
            verticalLineTo(19f)
            arcToRelative(2f, 2f, 0f, false, false, -2f, -1.5f)
            horizontalLineTo(3.5f)
            close()
            moveTo(20.5f, 6f)
            arcToRelative(2.5f, 2.5f, 0f, false, false, -2.5f, -1f)
            horizontalLineTo(14.5f)
            arcToRelative(2.5f, 2.5f, 0f, false, false, -2.5f, 2.5f)
            verticalLineTo(19f)
            arcToRelative(2f, 2f, 0f, false, true, 2f, -1.5f)
            horizontalLineTo(20.5f)
            close()
        }
    }

    val Headphones: ImageVector = icon("Headphones") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(4f, 14f)
            verticalLineTo(12f)
            arcToRelative(8f, 8f, 0f, false, true, 16f, 0f)
            verticalLineTo(14f)
            moveTo(4f, 14f)
            horizontalLineTo(6.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, 1.5f)
            verticalLineTo(18f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, -1.5f, 1.5f)
            horizontalLineTo(5.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, -1.5f, -1.5f)
            close()
            moveTo(20f, 14f)
            horizontalLineTo(17.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, false, -1.5f, 1.5f)
            verticalLineTo(18f)
            arcToRelative(1.5f, 1.5f, 0f, false, false, 1.5f, 1.5f)
            horizontalLineTo(18.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, false, 1.5f, -1.5f)
            close()
        }
    }

    val ExternalLink: ImageVector = icon("ExternalLink") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(14f, 5f)
            horizontalLineTo(19f)
            verticalLineTo(10f)
            moveTo(10f, 14f)
            lineTo(19f, 5f)
            moveTo(17f, 14f)
            verticalLineTo(17.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, -1.5f, 1.5f)
            horizontalLineTo(6.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, -1.5f, -1.5f)
            verticalLineTo(8.5f)
            arcToRelative(1.5f, 1.5f, 0f, false, true, 1.5f, -1.5f)
            horizontalLineTo(10f)
        }
    }

    val Edit: ImageVector = icon("Edit") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(4.5f, 19.5f)
            lineTo(8.5f, 18.5f)
            lineTo(18.5f, 8.5f)
            lineTo(15.5f, 5.5f)
            lineTo(5.5f, 15.5f)
            close()
            moveTo(13.5f, 7.5f)
            lineTo(16.5f, 10.5f)
        }
    }

    val WaterDrop: ImageVector = icon("WaterDrop") {
        path(
            stroke = stroke,
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ) {
            moveTo(12f, 3.2f)
            curveTo(12f, 3.2f, 6f, 10.4f, 6f, 14.5f)
            arcToRelative(6f, 6f, 0f, false, false, 12f, 0f)
            curveTo(18f, 10.4f, 12f, 3.2f, 12f, 3.2f)
            close()
        }
        path(
            stroke = stroke,
            strokeLineWidth = 1.6f,
            strokeLineCap = StrokeCap.Round,
        ) {
            moveTo(9.4f, 14.8f)
            arcToRelative(2.7f, 2.7f, 0f, false, false, 2.2f, 2.6f)
        }
    }
}
