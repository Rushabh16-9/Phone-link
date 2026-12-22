// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.files

/**
 * Priority-ordered offline queue planner (#19): ensures small latency-sensitive
 * items (clips, links, alerts) flush before large file uploads on reconnect.
 */
object OfflineQueueHelper {
    enum class ItemKind(val priority: Int) {
        CLIP(0),
        LINK(1),
        ALERT(2),
        SMALL_FILE(3),
        LARGE_FILE(4),
    }

    data class QueuedItem(
        val id: String,
        val kind: ItemKind,
        val sizeBytes: Long,
        val createdAtMs: Long,
        val attempts: Int = 0,
    )

    fun orderForFlush(items: List<QueuedItem>): List<QueuedItem> =
        items.sortedWith(compareBy<QueuedItem> { it.kind.priority }.thenBy { it.createdAtMs })

    fun nextRetryDelayMs(attempts: Int): Long {
        val clamped = attempts.coerceIn(0, 6)
        return 1_000L shl clamped // 1s .. 64s
    }
}
