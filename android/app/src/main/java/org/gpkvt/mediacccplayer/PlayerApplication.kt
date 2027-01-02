package org.gpkvt.mediacccplayer

import android.app.Application
import android.content.SharedPreferences
import org.gpkvt.mediacccplayer.core.Congress
import org.gpkvt.mediacccplayer.core.fetchCongresses
import org.gpkvt.mediacccplayer.core.fetchFeed
import org.gpkvt.mediacccplayer.core.fetchProgramme
import org.gpkvt.mediacccplayer.core.fetchRecordings
import org.gpkvt.mediacccplayer.core.fetchStreams
import org.gpkvt.mediacccplayer.core.resumePosition as coreResumePosition

/** Holds what outlives a screen. Tests replace [backend]. */
open class PlayerApplication : Application() {
    open val backend: Backend = CoreBackend

    val settings: SharedPreferences by lazy { getSharedPreferences("settings", MODE_PRIVATE) }

    val savedFeeds: SharedPreferences by lazy { getSharedPreferences("feeds", MODE_PRIVATE) }

    val history: WatchHistory by lazy {
        WatchHistory(getSharedPreferences("history", MODE_PRIVATE), backend::resumePosition)
    }
}

private object CoreBackend : Backend {
    override fun congresses() = fetchCongresses()

    override fun programme(congress: Congress) = fetchProgramme(congress)

    override fun recordings(guid: String) = fetchRecordings(guid)

    override fun streams(query: String, page: Int) = fetchStreams(query, page.toUInt())

    override fun feed(address: String) = fetchFeed(address)

    override fun resumePosition(positionMs: Long, durationMs: Long) =
        coreResumePosition(positionMs.toULong(), durationMs.toULong())?.toLong()
}
