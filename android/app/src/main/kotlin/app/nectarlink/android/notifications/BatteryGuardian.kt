// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.notifications

/**
 * Mobile Battery & Charging Guardian (#17): evaluates battery level,
 * charging target (e.g. 80% or 100%), and thermal state to alert the PC.
 */
object BatteryGuardian {
    enum class AlertKind {
        LOW_BATTERY,
        CHARGE_TARGET_REACHED,
        OVERHEAT,
    }

    data class Config(
        val lowThresholdPercent: Int = 15,
        val chargeTargetPercent: Int = 80,
        val maxTempTenthsC: Int = 430, // 43.0 °C
    )

    fun evaluate(
        levelPercent: Int,
        charging: Boolean,
        tempTenthsC: Int,
        config: Config = Config(),
    ): AlertKind? {
        if (tempTenthsC >= config.maxTempTenthsC) return AlertKind.OVERHEAT
        if (charging && levelPercent >= config.chargeTargetPercent) return AlertKind.CHARGE_TARGET_REACHED
        if (!charging && levelPercent <= config.lowThresholdPercent) return AlertKind.LOW_BATTERY
        return null
    }
}
