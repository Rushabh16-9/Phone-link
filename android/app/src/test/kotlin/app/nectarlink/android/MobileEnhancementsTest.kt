// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android

import app.nectarlink.android.camera.ScanEnhance
import app.nectarlink.android.clipboard.SmartClipActions
import app.nectarlink.android.core.PrivacyAuditHelper
import app.nectarlink.android.core.ShakeDetector
import app.nectarlink.android.files.OfflineQueueHelper
import app.nectarlink.android.notifications.BatteryGuardian
import app.nectarlink.android.notifications.QuickReplyTemplates
import app.nectarlink.android.notifications.WorkProfileFilter
import app.nectarlink.android.service.NetworkGuard
import app.nectarlink.android.service.PcActionTileHelper
import app.nectarlink.android.ui.FloatingRemoteHelper
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MobileEnhancementsTest {
    @Test
    fun floatingRemoteActionsRespectConnectionAndRemoteToggle() {
        assertTrue(FloatingRemoteHelper.availableActions(pcConnected = false, remoteControlAllowed = true).isEmpty())
        val basic = FloatingRemoteHelper.availableActions(pcConnected = true, remoteControlAllowed = false)
        assertEquals(2, basic.size)
        val full = FloatingRemoteHelper.availableActions(pcConnected = true, remoteControlAllowed = true)
        assertEquals(4, full.size)
    }

    @Test
    fun quickReplyTemplatesPrioritizeContext() {
        val eta = QuickReplyTemplates.suggestFor("Where are you?")
        assertEquals("omw", eta.first().id)
        val call = QuickReplyTemplates.suggestFor("Can I call you?")
        assertEquals("call_later", call.first().id)
    }

    @Test
    fun batteryGuardianDetectsLowChargeTargetAndOverheat() {
        assertEquals(BatteryGuardian.AlertKind.OVERHEAT, BatteryGuardian.evaluate(50, false, 440))
        assertEquals(BatteryGuardian.AlertKind.CHARGE_TARGET_REACHED, BatteryGuardian.evaluate(85, true, 320))
        assertEquals(BatteryGuardian.AlertKind.LOW_BATTERY, BatteryGuardian.evaluate(10, false, 300))
        assertNull(BatteryGuardian.evaluate(60, false, 300))
    }

    @Test
    fun shakeDetectorDebouncesAndDetectsFaceDown() {
        val detector = ShakeDetector(gThreshold = 2.4f, cooldownMs = 2_000L)
        assertFalse(detector.onAcceleration(0f, 0f, 9.8f, 1_000L))
        assertTrue(detector.onAcceleration(25f, 0f, 0f, 2_000L))
        assertFalse(detector.onAcceleration(25f, 0f, 0f, 2_500L))
        assertTrue(detector.onAcceleration(25f, 0f, 0f, 4_500L))
        assertTrue(ShakeDetector.isFaceDown(-9.5f))
    }

    @Test
    fun offlineQueueOrdersClipsBeforeLargeFiles() {
        val items = listOf(
            OfflineQueueHelper.QueuedItem("f", OfflineQueueHelper.ItemKind.LARGE_FILE, 10_000_000, 10),
            OfflineQueueHelper.QueuedItem("c", OfflineQueueHelper.ItemKind.CLIP, 20, 20),
        )
        val ordered = OfflineQueueHelper.orderForFlush(items)
        assertEquals("c", ordered.first().id)
        assertEquals(4_000L, OfflineQueueHelper.nextRetryDelayMs(2))
    }

    @Test
    fun workProfileFilterRespectsHoursAndFocus() {
        val rule = WorkProfileFilter.Rule(
            workPackages = setOf("com.slack"),
            focusAllowedPackages = setOf("com.whatsapp"),
            workStartHour = 9,
            workEndHour = 18,
        )
        assertTrue(WorkProfileFilter.shouldForward("com.slack", WorkProfileFilter.Profile.WORK_HOURS, 10, rule))
        assertFalse(WorkProfileFilter.shouldForward("com.slack", WorkProfileFilter.Profile.WORK_HOURS, 21, rule))
        assertFalse(WorkProfileFilter.shouldForward("com.slack", WorkProfileFilter.Profile.FOCUS, 10, rule))
        assertTrue(WorkProfileFilter.shouldForward("com.whatsapp", WorkProfileFilter.Profile.FOCUS, 10, rule))
    }

    @Test
    fun scanEnhanceSmartClipNetworkGuardTileAndPrivacyAudit() {
        assertEquals(255, ScanEnhance.clampLuma(240, ScanEnhance.Preset.CRISP_DOCUMENT))
        assertEquals(SmartClipActions.ClipKind.URL, SmartClipActions.classify("https://nectarlink.org"))
        assertEquals(SmartClipActions.ClipKind.OTP, SmartClipActions.classify("482910"))
        assertEquals(SmartClipActions.ClipKind.EMAIL, SmartClipActions.classify("bee@nectarlink.org"))

        assertEquals(
            NetworkGuard.BlockReason.METERED_NETWORK,
            NetworkGuard.checkHeavyTransfer(NetworkGuard.State(onWifi = false, metered = true, batteryPercent = 80, charging = false)),
        )
        assertNull(
            NetworkGuard.checkHeavyTransfer(NetworkGuard.State(onWifi = true, metered = false, batteryPercent = 80, charging = false)),
        )

        assertEquals(PcActionTileHelper.Mode.PLAY_PAUSE_MEDIA, PcActionTileHelper.nextMode(PcActionTileHelper.Mode.SEND_CLIPBOARD))

        val report = PrivacyAuditHelper.audit(
            PrivacyAuditHelper.Snapshot(
                pairedCount = 1,
                awayModeOn = false,
                dailyCountOn = false,
                elevatedOn = false,
                sensitiveTogglesEnabled = emptyList(),
            ),
        )
        assertEquals(10, report.scoreOutOf10)
    }
}
