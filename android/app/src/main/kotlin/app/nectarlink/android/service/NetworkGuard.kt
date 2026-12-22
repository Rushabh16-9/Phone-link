// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.service

/**
 * Mobile Network & Battery Saver Guard (#23): prevents heavy photo backups
 * or folder sync over metered cellular data or low battery unless overridden.
 */
object NetworkGuard {
    data class State(
        val onWifi: Boolean,
        val metered: Boolean,
        val batteryPercent: Int,
        val charging: Boolean,
        val allowMeteredSync: Boolean = false,
        val minBatteryPercent: Int = 20,
    )

    enum class BlockReason {
        METERED_NETWORK,
        LOW_BATTERY,
    }

    fun checkHeavyTransfer(state: State): BlockReason? {
        if (!state.charging && state.batteryPercent < state.minBatteryPercent) {
            return BlockReason.LOW_BATTERY
        }
        if ((!state.onWifi || state.metered) && !state.allowMeteredSync) {
            return BlockReason.METERED_NETWORK
        }
        return null
    }
}
