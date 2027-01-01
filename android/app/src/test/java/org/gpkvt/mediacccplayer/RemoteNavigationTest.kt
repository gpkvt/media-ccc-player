package org.gpkvt.mediacccplayer

import android.view.KeyEvent
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import java.util.concurrent.CountDownLatch
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Uses the app the way a remote does: with key events only. */
@RunWith(RobolectricTestRunner::class)
class RemoteNavigationTest {
    @get:Rule val compose = createAndroidComposeRule<MainActivity>()

    private val application: FakeApplication get() = ApplicationProvider.getApplicationContext()

    @Before
    fun waitForTalks() = waitForFocus("Talk 0")

    @Test
    fun startsOnTheFirstTalkOfTheNewestCongress() {
        compose.onNodeWithText("Day 1", substring = true).assertIsDisplayed()
        assertFocused("Talk 0")
    }

    @Test
    fun arrowsMoveThroughTheGrid() {
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        assertFocused("Talk 1")
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        assertFocused("Talk 4")
    }

    @Test
    fun backFromATalkReturnsToItsCard() {
        repeat(3) { press(KeyEvent.KEYCODE_DPAD_DOWN) }
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        assertFocused("Talk 10")
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")

        press(KeyEvent.KEYCODE_BACK)
        waitForFocus("Talk 10")
    }

    @Test
    fun backFromTheGridGoesToTheDaysAndThenLeaves() {
        repeat(3) { press(KeyEvent.KEYCODE_DPAD_DOWN) }
        press(KeyEvent.KEYCODE_BACK)
        waitForFocus("Day 1")
        assertFalse(compose.activity.isFinishing)

        press(KeyEvent.KEYCODE_BACK)
        assertTrue(compose.activity.isFinishing)
    }

    @Test
    fun choosesAnotherDay() {
        press(KeyEvent.KEYCODE_BACK)
        waitForFocus("Day 1")
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        compose.onNodeWithText("Talk 12").assertIsDisplayed()
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        assertFocused("Talk 1")
    }

    @Test
    fun choosesAnotherCongress() {
        press(KeyEvent.KEYCODE_DPAD_LEFT)
        focus("39C3", KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_UP)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Talk 0")
    }

    @Test
    fun leftLeadsToTheSelectedSource() {
        press(KeyEvent.KEYCODE_DPAD_LEFT)
        assertFocused("40C3")
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Talk 0")
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_LEFT)
        assertFocused("39C3")
    }

    @Test
    fun loadedTalksDoNotTakeTheFocusFromAnotherSource() {
        press(KeyEvent.KEYCODE_DPAD_LEFT)
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        val gate = CountDownLatch(1)
        application.backend.gate = gate
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        repeat(2) { press(KeyEvent.KEYCODE_DPAD_UP) }
        assertFocused("Gronkh.tv")

        gate.countDown()
        compose.waitUntil(5_000) {
            compose.onAllNodes(hasText("Talk 0")).fetchSemanticsNodes().isNotEmpty()
        }
        assertFocused("Gronkh.tv")
    }

    @Test
    fun showsAPlaybackErrorAfterTheProgressIsHidden() {
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        compose.mainClock.advanceTimeBy(6_000)
        // The address of the recording does not exist.
        compose.waitUntil(10_000) {
            compose.onAllNodes(hasText("Playback failed", substring = true))
                .fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test
    fun descriptionScrollsToItsEnd() {
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")
        repeat(14) { press(KeyEvent.KEYCODE_DPAD_DOWN) }
        assertFocused("Paragraph 7")
        compose.onNode(isFocused()).assertIsDisplayed()

        repeat(14) { press(KeyEvent.KEYCODE_DPAD_UP) }
        assertFocused("Play")
    }

    @Test
    fun opensSpeakersFromATalk() {
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        assertFocused("Ada")
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        compose.onNodeWithText("Ada writes programs.").assertIsDisplayed()
        waitForFocus("Talk 0")
        press(KeyEvent.KEYCODE_BACK)
        waitForFocus("Ada")
    }

    @Test
    fun talkWithoutRecordingFocusesItsSpeaker() {
        repeat(2) { press(KeyEvent.KEYCODE_DPAD_RIGHT) }
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Ada")
        compose.onNodeWithText("There is no released recording of this session.").assertIsDisplayed()
    }

    @Test
    fun searchLeadsToAResult() {
        press(KeyEvent.KEYCODE_BACK)
        waitForFocus("Day 1")
        press(KeyEvent.KEYCODE_DPAD_UP)
        assertFocused("Search")
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        compose.onNodeWithTag("query").assertIsFocused().performTextInput("7")
        compose.waitUntil { compose.onAllNodes(hasText("Talk 7")).fetchSemanticsNodes().isNotEmpty() }
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        assertFocused("Talk 7")
    }

    @Test
    fun retriesAfterAnError() {
        application.backend.failing = true
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Try again")
        application.backend.failing = false
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")
    }

    @Test
    fun changesTheVersion() {
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("1080p")
    }

    @Test
    fun offersToResume() {
        application.history.save("guid-0", 754_000, 3_600_000)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Resume at 12:34")
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        assertFocused("Start over")
    }

    @Test
    fun playbackOptionsOpenAndCloseWithTheRemote() {
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        compose.waitUntil { compose.onAllNodes(hasTestTag("player")).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("player").assertIsFocused()

        press(KeyEvent.KEYCODE_DPAD_DOWN)
        waitForFocus("1.0×")
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        assertFocused("1.25×")
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        compose.onNodeWithTag("options").assertDoesNotExist()
        compose.onNodeWithTag("player").assertIsFocused()
    }

    @Test
    fun upFromTheGridLeadsToTheSelectedDay() {
        press(KeyEvent.KEYCODE_BACK)
        waitForFocus("Day 1")
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        assertFocused("Talk 1")
        press(KeyEvent.KEYCODE_DPAD_UP)
        assertFocused("Day 2")
    }

    private fun openGronkh() {
        press(KeyEvent.KEYCODE_DPAD_LEFT)
        focus("Gronkh.tv", KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_UP)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Stream 0")
    }

    @Test
    fun streamsLoadWhileScrolling() {
        openGronkh()
        repeat(9) {
            press(KeyEvent.KEYCODE_DPAD_DOWN)
            compose.waitForIdle()
        }
        waitForFocus("Stream 27")

        press(KeyEvent.KEYCODE_BACK)
        waitForFocus("Search")
    }

    @Test
    fun playsAStreamFromAChapterAndListsChaptersInTheOptions() {
        openGronkh()
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        focus("Some Game", KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_UP)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        compose.waitUntil { compose.onAllNodes(hasTestTag("player")).fetchSemanticsNodes().isNotEmpty() }
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        compose.onNodeWithTag("options").assertExists()
        waitForFocus("Some Game")
        press(KeyEvent.KEYCODE_BACK)
        compose.onNodeWithTag("options").assertDoesNotExist()
        compose.onNodeWithTag("player").assertIsFocused()
    }

    @Test
    fun playLooksFocusedOnAStream() {
        openGronkh()
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        waitForFocus("Play")
        val play = compose.onNode(isFocused())
        val focused = play.brightness()
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        assertTrue(focused > compose.onNodeWithText("Play").brightness() + 0.3f)
    }

    /** Of the button's edge, where no text is. */
    private fun SemanticsNodeInteraction.brightness(): Float {
        val image = captureToImage()
        return image.toPixelMap()[image.width / 10, image.height / 2].luminance()
    }

    @Test
    fun searchesStreams() {
        openGronkh()
        press(KeyEvent.KEYCODE_DPAD_UP)
        assertFocused("Search")
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        compose.onNodeWithTag("query").assertIsFocused().performTextInput("29")
        compose.waitUntil(5_000) {
            compose.onAllNodes(hasText("Stream 29")).fetchSemanticsNodes().isNotEmpty()
        }
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        waitForFocus("Stream 29")
    }

    private fun press(keyCode: Int) {
        compose.runOnUiThread {
            compose.activity.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, keyCode))
            compose.activity.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_UP, keyCode))
        }
        compose.waitForIdle()
    }

    private fun focus(text: String, vararg keys: Int) {
        for (key in keys) {
            if (isFocusOn(text)) return
            press(key)
        }
        assertFocused(text)
    }

    private fun matches(text: String): SemanticsMatcher =
        hasText(text, substring = true) or hasAnyDescendant(hasText(text, substring = true))

    private fun isFocusOn(text: String) =
        compose.onAllNodes(isFocused() and matches(text)).fetchSemanticsNodes().isNotEmpty()

    private fun waitForFocus(text: String) = try {
        compose.waitUntil(5_000) { isFocusOn(text) }
    } catch (timeout: ComposeTimeoutException) {
        // Shows what has the focus instead.
        assertFocused(text)
        throw timeout
    }

    private fun assertFocused(text: String) {
        compose.onNode(isFocused()).assert(matches(text))
    }
}
