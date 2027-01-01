package org.gpkvt.mediacccplayer

import java.util.Locale
import org.gpkvt.mediacccplayer.ui.formatTime
import org.gpkvt.mediacccplayer.ui.languageName
import org.gpkvt.mediacccplayer.ui.readingBlocks
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TextTest {
    @Test
    fun splitsParagraphs() {
        assertEquals(listOf("One", "Two\nthree"), readingBlocks("One\r\n\r\n\n Two\nthree\n"))
        assertEquals(emptyList<String>(), readingBlocks(" \n "))
    }

    @Test
    fun splitsLongParagraphsWithoutLosingWords() {
        for (text in listOf("A short sentence. ".repeat(100), "word ".repeat(500), "x".repeat(2000))) {
            val blocks = readingBlocks(text)
            assertTrue(blocks.all { it.length <= 420 })
            assertEquals(text.filterNot(Char::isWhitespace), blocks.joinToString("").filterNot(Char::isWhitespace))
        }
    }

    @Test
    fun namesLanguages() {
        assertEquals(languageName("de"), languageName("deu"))
        assertEquals(Locale.GERMAN.displayLanguage, languageName("deu"))
        assertEquals("xyz", languageName("xyz"))
    }

    @Test
    fun formatsTimes() {
        assertEquals("0:05", formatTime(5_900))
        assertEquals("59:59", formatTime(3_599_000))
        assertEquals("1:02:03", formatTime(3_723_000))
    }
}
