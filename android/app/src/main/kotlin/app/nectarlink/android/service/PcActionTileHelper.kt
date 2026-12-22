// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.service

/**
 * Quick-Settings Tile Action Hub helper (#24): formats tile state and
 * cycles/dispatches PC quick actions (Send Clipboard, Play/Pause Media, Lock PC).
 */
object PcActionTileHelper {
    enum class Mode(val label: String) {
        SEND_CLIPBOARD("Send clipboard"),
        PLAY_PAUSE_MEDIA("PC Play/Pause"),
        LOCK_PC("Lock PC"),
    }

    fun nextMode(current: Mode): Mode = when (current) {
        Mode.SEND_CLIPBOARD -> Mode.PLAY_PAUSE_MEDIA
        Mode.PLAY_PAUSE_MEDIA -> Mode.LOCK_PC
        Mode.LOCK_PC -> Mode.SEND_CLIPBOARD
    }
}
