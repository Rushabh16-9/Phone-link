// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.notifications

/**
 * App-specific notification forwarding profiles (#20): allows muting work
 * or noisy apps outside configured hours or during Focus mode.
 */
object WorkProfileFilter {
    enum class Profile {
        ALL,
        WORK_HOURS,
        PERSONAL_ONLY,
        FOCUS,
    }

    data class Rule(
        val workPackages: Set<String> = emptySet(),
        val focusAllowedPackages: Set<String> = emptySet(),
        val workStartHour: Int = 9,
        val workEndHour: Int = 18,
    )

    fun shouldForward(
        packageName: String,
        profile: Profile,
        hourOfDay: Int,
        rule: Rule = Rule(),
    ): Boolean = when (profile) {
        Profile.ALL -> true
        Profile.WORK_HOURS -> {
            val inHours = hourOfDay in rule.workStartHour until rule.workEndHour
            inHours || packageName !in rule.workPackages
        }
        Profile.PERSONAL_ONLY -> packageName !in rule.workPackages
        Profile.FOCUS -> packageName in rule.focusAllowedPackages
    }
}
