// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.camera

/**
 * Document scan tone & contrast preset helper (#21) for Continuity Camera.
 */
object ScanEnhance {
    enum class Preset(val contrast: Float, val grayscale: Boolean) {
        ORIGINAL(1.0f, false),
        CRISP_DOCUMENT(1.35f, false),
        BLACK_AND_WHITE(1.6f, true),
    }

    fun clampLuma(value: Int, preset: Preset): Int {
        val centered = (value - 128) * preset.contrast + 128f
        return centered.toInt().coerceIn(0, 255)
    }
}
