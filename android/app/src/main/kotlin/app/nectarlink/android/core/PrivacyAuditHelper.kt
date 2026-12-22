// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.core

/**
 * Mobile Privacy & Audit Dashboard helper (#25): computes a live privacy
 * posture summary and supports one-tap "Panic Pause All Sharing".
 */
object PrivacyAuditHelper {
    data class Snapshot(
        val pairedCount: Int,
        val awayModeOn: Boolean,
        val dailyCountOn: Boolean,
        val elevatedOn: Boolean,
        val sensitiveTogglesEnabled: List<String>,
    )

    data class Report(
        val scoreOutOf10: Int,
        val highlights: List<String>,
        val panicPausedToggles: Set<String>,
    )

    private val highSensitivity = setOf("storage", "remote_files", "pc_mirror", "remote_input", "commands", "unlock", "backup")

    fun audit(snapshot: Snapshot): Report {
        var score = 10
        val notes = mutableListOf<String>()
        if (snapshot.awayModeOn) {
            score -= 1
            notes.add("Connect over mobile data (relay) is active")
        }
        if (snapshot.dailyCountOn) {
            notes.add("Anonymous daily install count is enabled")
        }
        if (snapshot.elevatedOn) {
            notes.add("Elevated shell helper is active")
        }
        val sensitiveOn = snapshot.sensitiveTogglesEnabled.filter { it in highSensitivity }
        if (sensitiveOn.isNotEmpty()) {
            score -= 1
            notes.add("High-sensitivity toggles enabled: ${sensitiveOn.joinToString(", ")}")
        }
        return Report(
            scoreOutOf10 = score.coerceIn(1, 10),
            highlights = notes,
            panicPausedToggles = highSensitivity,
        )
    }
}
