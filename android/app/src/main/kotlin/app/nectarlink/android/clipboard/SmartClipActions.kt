// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.clipboard

/**
 * Smart clipboard entity detector (#22): classifies copied text on Android
 * into actionable kinds (URL, Email, Phone, OTP, Code, Plain) without network calls.
 */
object SmartClipActions {
    enum class ClipKind {
        URL,
        EMAIL,
        PHONE,
        OTP,
        CODE,
        PLAIN,
    }

    private val urlRegex = Regex("""^https?://\S+$""", RegexOption.IGNORE_CASE)
    private val emailRegex = Regex("""^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}$""")
    private val phoneRegex = Regex("""^\+?[0-9][0-9\s\-()]{6,18}$""")
    private val otpRegex = Regex("""^\d{4,8}$""")

    fun classify(raw: String): ClipKind {
        val s = raw.trim()
        if (s.isEmpty()) return ClipKind.PLAIN
        return when {
            urlRegex.matches(s) -> ClipKind.URL
            emailRegex.matches(s) -> ClipKind.EMAIL
            otpRegex.matches(s) -> ClipKind.OTP
            phoneRegex.matches(s) -> ClipKind.PHONE
            (s.startsWith("{") && s.endsWith("}")) || s.contains("fun ") || s.contains("fn ") -> ClipKind.CODE
            else -> ClipKind.PLAIN
        }
    }
}
