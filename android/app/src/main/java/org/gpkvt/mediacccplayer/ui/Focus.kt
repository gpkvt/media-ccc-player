package org.gpkvt.mediacccplayer.ui

import androidx.compose.foundation.focusGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged

private const val SETTLE_FRAMES = 5

/**
 * Remembers which item of a screen has the focus and gives it back on return.
 *
 * A remote needs exactly one focused item at any time. Without this, leaving a
 * screen would lose the user's place in long lists.
 */
@Stable
class FocusMemory(initial: String?) {
    /** The item that last had the focus. */
    var last: String? = initial
        internal set

    /** The item that takes the focus as soon as it is on screen. */
    var wanted: String? by mutableStateOf(initial)
}

@Composable
fun rememberFocusMemory(initial: String? = null): FocusMemory = rememberSaveable(
    saver = Saver(save = { it.last.orEmpty() }, restore = { FocusMemory(it.ifEmpty { null }) }),
) { FocusMemory(initial) }

/**
 * Keeps the focus out of a new screen until its first frame.
 *
 * When the old screen goes away, Android at once focuses something on the new
 * one. Its items do not notice that yet, and would never look focused.
 */
@Composable
fun Modifier.focusableAfterFirstFrame(): Modifier {
    var drawn by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        withFrameNanos {}
        drawn = true
    }
    return this
        .focusProperties { onEnter = { if (!drawn) cancelFocusChange() } }
        .focusGroup()
}

/** Registers an item under a [key] that is unique on its screen. */
@Composable
fun Modifier.remembersFocus(memory: FocusMemory, key: String): Modifier {
    val requester = remember { FocusRequester() }
    val wanted = memory.wanted == key
    val focused = remember { mutableStateOf(false) }
    LaunchedEffect(wanted) {
        if (wanted) {
            // A new screen or an item of a lazy list may still need a frame until it
            // can be focused.
            while (!requester.requestFocus(FocusDirection.Enter)) withFrameNanos {}
            // Android clears the focus when the screen that had it goes away, which
            // may happen only now. Focus that moved to another item stays there.
            repeat(SETTLE_FRAMES) {
                withFrameNanos {}
                if (!focused.value && memory.last == key) {
                    requester.requestFocus(FocusDirection.Enter)
                }
            }
            // Something else may be wanted by now.
            if (memory.wanted == key) memory.wanted = null
        }
    }
    return this
        .focusRequester(requester)
        .onFocusChanged {
            focused.value = it.hasFocus
            if (it.hasFocus) memory.last = key
        }
}
