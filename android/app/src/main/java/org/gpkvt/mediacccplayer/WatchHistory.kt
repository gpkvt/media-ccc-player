package org.gpkvt.mediacccplayer

import android.content.SharedPreferences
import androidx.compose.runtime.mutableStateMapOf
import androidx.core.content.edit

/**
 * Remembers how far each talk was watched, on this device only.
 *
 * Progress belongs to the talk's GUID, so all versions of a talk share it.
 */
class WatchHistory(
    private val preferences: SharedPreferences,
    private val resumePosition: (positionMs: Long, durationMs: Long) -> Long?,
) {
    private data class Progress(val positionMs: Long, val durationMs: Long)

    private val entries = mutableStateMapOf<String, Progress>()

    init {
        for ((guid, value) in preferences.all) {
            val (position, duration) = (value as? String)
                ?.split(':')
                ?.mapNotNull(String::toLongOrNull)
                ?.takeIf { it.size == 2 }
                ?: continue
            entries[guid] = Progress(position, duration)
        }
    }

    /** Where to resume, or null to start from the beginning. */
    fun resumeAt(guid: String): Long? =
        entries[guid]?.let { resumePosition(it.positionMs, it.durationMs) }

    /** The watched share from 0 to 1, or null for talks that are not in progress. */
    fun fraction(guid: String): Float? {
        val duration = entries[guid]?.durationMs?.takeIf { it > 0 } ?: return null
        return resumeAt(guid)?.let { (it.toFloat() / duration).coerceIn(0f, 1f) }
    }

    fun save(guid: String, positionMs: Long, durationMs: Long) {
        entries[guid] = Progress(positionMs, durationMs)
        // Finished and barely started talks need no entry after a restart.
        preferences.edit {
            if (resumePosition(positionMs, durationMs) == null) {
                remove(guid)
            } else {
                putString(guid, "$positionMs:$durationMs")
            }
        }
    }
}
