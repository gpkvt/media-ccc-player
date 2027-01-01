package org.gpkvt.mediacccplayer.ui

import android.view.KeyEvent

sealed interface RemoteAction {
    data class Seek(val byMs: Long) : RemoteAction

    /** To the next chapter, or back to the start of the current or previous one. */
    data class Chapter(val forward: Boolean) : RemoteAction

    data object Toggle : RemoteAction

    data object Play : RemoteAction

    data object Pause : RemoteAction

    data object Stop : RemoteAction

    data object Options : RemoteAction

    data object ShowProgress : RemoteAction
}

/** Where a chapter key leads, or null if there is no further chapter. */
fun chapterTarget(chapterStarts: List<Long>, positionMs: Long, forward: Boolean): Long? =
    if (forward) {
        chapterStarts.firstOrNull { it > positionMs }
    } else {
        // Shortly after the start of a chapter, Previous means the one before.
        chapterStarts.lastOrNull { it < positionMs - 5_000 } ?: chapterStarts.firstOrNull()
    }

/** A key press during playback. Dedicated media keys also work in menus. */
data class RemoteCommand(val action: RemoteAction, val mediaKey: Boolean = false)

/**
 * Translates a key of the remote during playback.
 *
 * Returns null for keys that the player leaves to the system, such as Back.
 */
fun remoteCommand(event: KeyEvent): RemoteCommand? {
    if (event.action != KeyEvent.ACTION_DOWN) return null

    // Holding an arrow crosses a one-hour talk in seconds, not minutes.
    val step = when {
        event.repeatCount < 5 -> 10_000L
        event.repeatCount < 20 -> 30_000L
        else -> 60_000L
    }
    when (event.keyCode) {
        KeyEvent.KEYCODE_DPAD_LEFT -> return RemoteCommand(RemoteAction.Seek(-step))
        KeyEvent.KEYCODE_DPAD_RIGHT -> return RemoteCommand(RemoteAction.Seek(step))
        KeyEvent.KEYCODE_MEDIA_REWIND -> return RemoteCommand(RemoteAction.Seek(-step), true)
        KeyEvent.KEYCODE_MEDIA_FAST_FORWARD -> return RemoteCommand(RemoteAction.Seek(step), true)
    }

    // A held key must not toggle again and again.
    if (event.repeatCount > 0) return null
    return when (event.keyCode) {
        KeyEvent.KEYCODE_DPAD_CENTER,
        KeyEvent.KEYCODE_ENTER,
        KeyEvent.KEYCODE_NUMPAD_ENTER,
        KeyEvent.KEYCODE_SPACE,
        -> RemoteCommand(RemoteAction.Toggle)
        KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> RemoteCommand(RemoteAction.Toggle, true)
        KeyEvent.KEYCODE_MEDIA_PLAY -> RemoteCommand(RemoteAction.Play, true)
        KeyEvent.KEYCODE_MEDIA_PAUSE -> RemoteCommand(RemoteAction.Pause, true)
        KeyEvent.KEYCODE_MEDIA_STOP -> RemoteCommand(RemoteAction.Stop, true)
        KeyEvent.KEYCODE_MEDIA_NEXT,
        KeyEvent.KEYCODE_CHANNEL_UP,
        -> RemoteCommand(RemoteAction.Chapter(forward = true), true)
        KeyEvent.KEYCODE_MEDIA_PREVIOUS,
        KeyEvent.KEYCODE_CHANNEL_DOWN,
        -> RemoteCommand(RemoteAction.Chapter(forward = false), true)
        KeyEvent.KEYCODE_DPAD_DOWN -> RemoteCommand(RemoteAction.Options)
        KeyEvent.KEYCODE_MENU,
        KeyEvent.KEYCODE_SETTINGS,
        KeyEvent.KEYCODE_MEDIA_AUDIO_TRACK,
        -> RemoteCommand(RemoteAction.Options, true)
        KeyEvent.KEYCODE_DPAD_UP,
        KeyEvent.KEYCODE_INFO,
        -> RemoteCommand(RemoteAction.ShowProgress)
        else -> null
    }
}
