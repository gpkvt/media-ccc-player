package org.gpkvt.mediacccplayer

import android.view.KeyEvent
import org.gpkvt.mediacccplayer.ui.RemoteAction
import org.gpkvt.mediacccplayer.ui.RemoteCommand
import org.gpkvt.mediacccplayer.ui.remoteCommand
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class RemoteControlTest {
    private fun down(keyCode: Int, repeat: Int = 0) =
        remoteCommand(KeyEvent(0, 0, KeyEvent.ACTION_DOWN, keyCode, repeat))

    @Test
    fun holdingAnArrowSeeksFaster() {
        assertEquals(RemoteAction.Seek(10_000), down(KeyEvent.KEYCODE_DPAD_RIGHT)?.action)
        assertEquals(RemoteAction.Seek(-30_000), down(KeyEvent.KEYCODE_DPAD_LEFT, 10)?.action)
        assertEquals(RemoteAction.Seek(60_000), down(KeyEvent.KEYCODE_DPAD_RIGHT, 50)?.action)
    }

    @Test
    fun holdingOkTogglesOnce() {
        assertEquals(RemoteCommand(RemoteAction.Toggle), down(KeyEvent.KEYCODE_DPAD_CENTER))
        assertNull(down(KeyEvent.KEYCODE_DPAD_CENTER, 1))
    }

    @Test
    fun leavesBackAndReleasedKeysToTheSystem() {
        assertNull(down(KeyEvent.KEYCODE_BACK))
        assertNull(remoteCommand(KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_DPAD_CENTER)))
    }
}
