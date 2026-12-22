// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.ui

import android.content.Context
import android.provider.Settings

/**
 * Coordinates the optional floating quick-remote overlay bubble (#7):
 * exposes Play/Pause PC Media, Mute PC, Lock PC, and Send Clipboard
 * actions when the user has granted overlay permission.
 */
object FloatingRemoteHelper {
    enum class QuickAction {
        PLAY_PAUSE_PC_MEDIA,
        MUTE_PC,
        LOCK_PC,
        SEND_CLIPBOARD,
    }

    fun canDrawOverlay(context: Context): Boolean = Settings.canDrawOverlays(context)

    fun availableActions(pcConnected: Boolean, remoteControlAllowed: Boolean): List<QuickAction> {
        if (!pcConnected) return emptyList()
        val list = mutableListOf(QuickAction.SEND_CLIPBOARD, QuickAction.PLAY_PAUSE_PC_MEDIA)
        if (remoteControlAllowed) {
            list.add(QuickAction.MUTE_PC)
            list.add(QuickAction.LOCK_PC)
        }
        return list
    }
}
