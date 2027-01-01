package org.gpkvt.mediacccplayer.ui

import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import org.gpkvt.mediacccplayer.core.Recording

private const val MAX_BLOCK = 420

/** The type of an adaptive stream, whose player picks the quality itself. */
const val HLS = "application/x-mpegURL"

/**
 * Splits a text into blocks that are small enough to step through.
 *
 * A remote scrolls by moving the focus, so no block may be taller than the screen.
 */
fun readingBlocks(text: String): List<String> = text
    .replace("\r\n", "\n")
    .split(Regex("\n\\s*\n"))
    .map(String::trim)
    .filter(String::isNotEmpty)
    .flatMap(::splitLongBlock)

private fun splitLongBlock(block: String): List<String> {
    val parts = mutableListOf<String>()
    var rest = block
    while (rest.length > MAX_BLOCK) {
        val head = rest.take(MAX_BLOCK)
        val sentenceEnd = Regex("[.!?:;]\\s|\n").findAll(head).lastOrNull()?.range?.last
        val cut = sentenceEnd?.takeIf { it > MAX_BLOCK / 3 }
            ?: head.lastIndexOf(' ').takeIf { it > 0 }
            ?: (MAX_BLOCK - 1)
        parts += rest.take(cut + 1).trim()
        rest = rest.drop(cut + 1).trim()
    }
    if (rest.isNotEmpty()) parts += rest
    return parts
}

fun formatTime(milliseconds: Long): String {
    val seconds = milliseconds.coerceAtLeast(0) / 1000
    val minutes = seconds / 60
    return if (minutes >= 60) {
        "%d:%02d:%02d".format(Locale.ROOT, minutes / 60, minutes % 60, seconds % 60)
    } else {
        "%d:%02d".format(Locale.ROOT, minutes, seconds % 60)
    }
}

fun formatDay(isoDate: String): String =
    LocalDate.parse(isoDate).format(DateTimeFormatter.ofPattern("EEE d MMM", Locale.getDefault()))

fun formatDate(isoDate: String): String =
    LocalDate.parse(isoDate).format(DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG))

private val twoLetterCodes: Map<String, String> by lazy {
    Locale.getISOLanguages().associateBy { Locale.forLanguageTag(it).isO3Language }
}

/** Turns a code such as "deu" or "de" into a language name. */
fun languageName(code: String): String {
    val language = code.lowercase(Locale.ROOT)
    return Locale.forLanguageTag(twoLetterCodes[language] ?: language)
        .displayLanguage
        .ifEmpty { code }
}

/** Describes a version, such as "1080p · MP4 · German, English". */
fun Recording.label(audioOnlyLabel: String): String {
    val format = mimeType.substringAfter('/').substringBefore(';').uppercase(Locale.ROOT) +
        if ("av01" in mimeType) " AV1" else ""
    return listOfNotNull(
        if (audioOnly) audioOnlyLabel else height?.let { "${it}p" },
        format,
        languages.joinToString { languageName(it) }.ifEmpty { null },
    ).joinToString(" · ")
}
