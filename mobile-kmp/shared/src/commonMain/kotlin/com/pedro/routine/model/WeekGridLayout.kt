package com.pedro.routine.model

import kotlinx.datetime.TimeZone

data class GridHourBounds(
    val startHour: Int,
    val endHour: Int,
)

data class PositionedBlock(
    val block: TimeBlock,
    val startMinuteOfDay: Int,
    val endMinuteOfDay: Int,
    val columnIndex: Int,
    val columnCount: Int,
)

private data class BlockSpan(
    val block: TimeBlock,
    val startMinute: Int,
    val endMinute: Int,
)

private fun extractBlockSpan(
    block: TimeBlock,
    timeZone: TimeZone,
): BlockSpan? {
    val startDt = parseLocalDateTimeOrNull(block.startAt, timeZone) ?: return null
    val endDt = parseLocalDateTimeOrNull(block.endAt, timeZone) ?: return null
    val startMin = (startDt.hour * 60 + startDt.minute).coerceIn(0, 1439)
    val rawEndMin = if (endDt.date > startDt.date) {
        1440
    } else {
        (endDt.hour * 60 + endDt.minute).coerceIn(0, 1440)
    }
    val endMin = rawEndMin.coerceAtLeast((startMin + 1).coerceAtMost(1440))
    return BlockSpan(block = block, startMinute = startMin, endMinute = endMin)
}

fun computeGridHourBounds(
    blocks: List<TimeBlock>,
    defaultStartHour: Int = 7,
    defaultEndHour: Int = 22,
    timeZone: TimeZone = TimeZone.currentSystemDefault(),
): GridHourBounds {
    val spans = blocks.mapNotNull { extractBlockSpan(it, timeZone) }
    if (spans.isEmpty()) {
        return GridHourBounds(
            startHour = defaultStartHour.coerceIn(0, 23),
            endHour = defaultEndHour.coerceIn(1, 24),
        )
    }
    val minStartHour = spans.minOf { it.startMinute / 60 }
    val maxEndHour = spans.maxOf { ((it.endMinute + 59) / 60).coerceAtMost(24) }
    val start = minOf(defaultStartHour, minStartHour).coerceIn(0, 23)
    val end = maxOf(defaultEndHour, maxEndHour).coerceIn(start + 1, 24)
    return GridHourBounds(startHour = start, endHour = end)
}

fun layoutOverlappingBlocks(
    blocks: List<TimeBlock>,
    timeZone: TimeZone = TimeZone.currentSystemDefault(),
): List<PositionedBlock> {
    val sorted = blocks
        .mapNotNull { extractBlockSpan(it, timeZone) }
        .sortedWith(compareBy<BlockSpan> { it.startMinute }.thenByDescending { it.endMinute }.thenBy { it.block.id })

    if (sorted.isEmpty()) return emptyList()

    // Partition into connected overlap clusters
    val clusters = mutableListOf<MutableList<BlockSpan>>()
    var currentCluster = mutableListOf<BlockSpan>()
    var clusterMaxEnd = -1

    for (span in sorted) {
        if (currentCluster.isEmpty() || span.startMinute < clusterMaxEnd) {
            currentCluster.add(span)
            clusterMaxEnd = maxOf(clusterMaxEnd, span.endMinute)
        } else {
            clusters.add(currentCluster)
            currentCluster = mutableListOf(span)
            clusterMaxEnd = span.endMinute
        }
    }
    if (currentCluster.isNotEmpty()) {
        clusters.add(currentCluster)
    }

    val result = mutableListOf<PositionedBlock>()
    for (cluster in clusters) {
        val columnEndTimes = mutableListOf<Int>()
        val assignedColumns = mutableListOf<Pair<BlockSpan, Int>>()

        for (span in cluster) {
            var chosenCol = -1
            for (c in columnEndTimes.indices) {
                if (columnEndTimes[c] <= span.startMinute) {
                    chosenCol = c
                    columnEndTimes[c] = span.endMinute
                    break
                }
            }
            if (chosenCol == -1) {
                chosenCol = columnEndTimes.size
                columnEndTimes.add(span.endMinute)
            }
            assignedColumns.add(span to chosenCol)
        }

        val totalCols = columnEndTimes.size.coerceAtLeast(1)
        for ((span, col) in assignedColumns) {
            result.add(
                PositionedBlock(
                    block = span.block,
                    startMinuteOfDay = span.startMinute,
                    endMinuteOfDay = span.endMinute,
                    columnIndex = col,
                    columnCount = totalCols,
                ),
            )
        }
    }

    return result
}
