package com.pedro.routine.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

const val MEDIA_TITLE_MAX_CHARS = 200
const val MEDIA_REASON_MAX_CHARS = 2000
const val MEDIA_URL_MAX_CHARS = 1000
const val MEDIA_MAX_TAGS = 10
const val MEDIA_TAG_MAX_CHARS = 40

data class MediaFormValidation(
    val titleError: String? = null,
    val reasonError: String? = null,
    val urlError: String? = null,
) {
    val isValid: Boolean get() = titleError == null && reasonError == null && urlError == null
}

fun validateMediaFormInput(
    title: String,
    reason: String,
    url: String,
): MediaFormValidation {
    val cleanTitle = title.trim()
    val titleErr = when {
        cleanTitle.isEmpty() -> "Informe o título."
        cleanTitle.length > MEDIA_TITLE_MAX_CHARS -> "Máximo de $MEDIA_TITLE_MAX_CHARS caracteres."
        else -> null
    }
    val cleanReason = reason.trim()
    val reasonErr = when {
        cleanReason.isEmpty() -> "Informe o motivo pelo qual você salvou."
        cleanReason.length > MEDIA_REASON_MAX_CHARS -> "Máximo de $MEDIA_REASON_MAX_CHARS caracteres."
        else -> null
    }
    val cleanUrl = url.trim()
    val lowerUrl = cleanUrl.lowercase()
    val urlErr = when {
        cleanUrl.isEmpty() -> null
        cleanUrl.length > MEDIA_URL_MAX_CHARS -> "Link muito longo (máximo $MEDIA_URL_MAX_CHARS caracteres)."
        !lowerUrl.startsWith("http://") && !lowerUrl.startsWith("https://") ->
            "O link deve começar com http:// ou https://."
        else -> null
    }
    return MediaFormValidation(
        titleError = titleErr,
        reasonError = reasonErr,
        urlError = urlErr,
    )
}

fun resolveDrawerSettleOpen(
    progress: Float,
    lastDragDeltaPx: Float,
    startedOpen: Boolean,
): Boolean = if (!startedOpen) {
    progress > 0.35f || lastDragDeltaPx > 8f
} else {
    progress > 0.55f && lastDragDeltaPx >= -6f
}

@Serializable
enum class MediaKind(val wire: String, val labelPt: String) {
    @SerialName("read")
    READ("read", "Ler"),

    @SerialName("listen")
    LISTEN("listen", "Ouvir"),

    @SerialName("watch")
    WATCH("watch", "Assistir");
}

@Serializable
enum class MediaStatus(val wire: String, val labelPt: String) {
    @SerialName("queued")
    QUEUED("queued", "Na fila"),

    @SerialName("in_progress")
    IN_PROGRESS("in_progress", "Em andamento"),

    @SerialName("done")
    DONE("done", "Concluído");
}

@Serializable
data class MediaItem(
    val id: String,
    val kind: MediaKind,
    val title: String,
    val reason: String,
    val url: String? = null,
    val tags: List<String> = emptyList(),
    val status: MediaStatus = MediaStatus.QUEUED,
    @SerialName("created_at") val createdAt: String = "",
    @SerialName("updated_at") val updatedAt: String = "",
    @SerialName("completed_at") val completedAt: String? = null,
)

@Serializable
data class MediaCounts(
    @SerialName("total_active") val totalActive: Int = 0,
    @SerialName("in_progress") val inProgress: Int = 0,
    @SerialName("active_read") val activeRead: Int = 0,
    @SerialName("active_listen") val activeListen: Int = 0,
    @SerialName("active_watch") val activeWatch: Int = 0,
    val done: Int = 0,
)

@Serializable
data class MediaListResponse(
    val items: List<MediaItem> = emptyList(),
    val counts: MediaCounts = MediaCounts(),
)

@Serializable
data class CreateMediaItemRequest(
    val kind: MediaKind,
    val title: String,
    val reason: String,
    val url: String? = null,
    val tags: List<String> = emptyList(),
    val status: MediaStatus? = null,
)

@Serializable
data class UpdateMediaItemRequest(
    val kind: MediaKind? = null,
    val title: String? = null,
    val reason: String? = null,
    val url: String? = null,
    val tags: List<String>? = null,
    val status: MediaStatus? = null,
)

@Serializable
data class DeleteMediaItemResponse(
    val deleted: Boolean = false,
)

data class MediaHomeSummary(
    val totalActive: Int,
    val inProgressItems: List<MediaItem>,
    val latestQueuedItem: MediaItem?,
    val activeRead: Int,
    val activeListen: Int,
    val activeWatch: Int,
)

fun foldMediaSearchText(raw: String): String {
    val sb = StringBuilder(raw.length)
    for (ch in raw.lowercase()) {
        sb.append(
            when (ch) {
                'á', 'à', 'â', 'ã', 'ä', 'å' -> 'a'
                'é', 'è', 'ê', 'ë' -> 'e'
                'í', 'ì', 'î', 'ï' -> 'i'
                'ó', 'ò', 'ô', 'õ', 'ö' -> 'o'
                'ú', 'ù', 'û', 'ü' -> 'u'
                'ç' -> 'c'
                'ñ' -> 'n'
                else -> ch
            },
        )
    }
    return sb.toString()
}

fun filterMediaItems(
    items: List<MediaItem>,
    kindFilter: MediaKind?,
    showDone: Boolean,
    query: String,
): List<MediaItem> {
    val needle = foldMediaSearchText(query.trim())
    return items.filter { item ->
        val matchesStatus = if (showDone) {
            item.status == MediaStatus.DONE
        } else {
            item.status != MediaStatus.DONE
        }
        if (!matchesStatus) return@filter false
        if (kindFilter != null && item.kind != kindFilter) return@filter false
        if (needle.isEmpty()) return@filter true
        foldMediaSearchText(item.title).contains(needle) ||
            foldMediaSearchText(item.reason).contains(needle) ||
            item.tags.any { foldMediaSearchText(it).contains(needle) }
    }
}

fun parseTagsInput(raw: String): List<String> {
    val out = mutableListOf<String>()
    for (part in raw.split(',', ';')) {
        val cleaned = part.trim().lowercase().take(MEDIA_TAG_MAX_CHARS).trim()
        if (cleaned.isEmpty() || cleaned in out) continue
        out.add(cleaned)
        if (out.size >= MEDIA_MAX_TAGS) break
    }
    return out
}

fun formatTagsInput(tags: List<String>): String = tags.joinToString(", ")

fun buildMediaHomeHighlight(
    items: List<MediaItem>,
    counts: MediaCounts,
): MediaHomeSummary {
    val inProgress = items.filter { it.status == MediaStatus.IN_PROGRESS }.take(2)
    val latestQueued = if (inProgress.isEmpty()) {
        items.firstOrNull { it.status == MediaStatus.QUEUED }
    } else {
        null
    }
    return MediaHomeSummary(
        totalActive = counts.totalActive,
        inProgressItems = inProgress,
        latestQueuedItem = latestQueued,
        activeRead = counts.activeRead,
        activeListen = counts.activeListen,
        activeWatch = counts.activeWatch,
    )
}
