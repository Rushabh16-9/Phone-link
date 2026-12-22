// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.core

import kotlin.math.sqrt

/**
 * Accelerometer shake & flip-face-down gesture detector (#18) with
 * cooldown debouncing to trigger Silence Call, Lock PC, or Send Clipboard.
 */
class ShakeDetector(
    private val gThreshold: Float = 2.4f,
    private val cooldownMs: Long = 2_000L,
) {
    private var lastTriggerMs: Long = -cooldownMs

    fun onAcceleration(x: Float, y: Float, z: Float, nowMs: Long): Boolean {
        val gForce = sqrt(x * x + y * y + z * z) / 9.80665f
        if (gForce < gThreshold) return false
        if (nowMs - lastTriggerMs < cooldownMs) return false
        lastTriggerMs = nowMs
        return true
    }

    companion object {
        fun isFaceDown(zAccel: Float): Boolean = zAccel <= -8.5f
    }
}
