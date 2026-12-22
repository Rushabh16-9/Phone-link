// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.notifications

/**
 * One-tap customizable quick-reply & call-decline templates (#16)
 * for notifications, SMS, and incoming calls.
 */
object QuickReplyTemplates {
    data class Template(val id: String, val label: String, val text: String)

    val defaults: List<Template> = listOf(
        Template("omw", "On my way", "On my way!"),
        Template("meeting", "In a meeting", "I'm in a meeting right now — I'll get back to you soon."),
        Template("call_later", "Call later", "Can't talk right now, I'll call you back in a bit."),
        Template("got_it", "Got it", "Got it, thanks!"),
    )

    fun suggestFor(incomingText: String, custom: List<Template> = emptyList()): List<Template> {
        val pool = (custom + defaults).distinctBy { it.id }
        val lower = incomingText.lowercase()
        val prioritized = when {
            "where" in lower || "eta" in lower -> listOf("omw", "meeting")
            "call" in lower || "free" in lower -> listOf("call_later", "meeting")
            else -> listOf("got_it", "omw")
        }
        return pool.sortedBy { t ->
            val idx = prioritized.indexOf(t.id)
            if (idx >= 0) idx else Int.MAX_VALUE
        }.take(4)
    }
}
