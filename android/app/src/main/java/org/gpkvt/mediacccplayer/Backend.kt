package org.gpkvt.mediacccplayer

import org.gpkvt.mediacccplayer.core.Congress
import org.gpkvt.mediacccplayer.core.Feed
import org.gpkvt.mediacccplayer.core.ProgrammeInterface
import org.gpkvt.mediacccplayer.core.Recording
import org.gpkvt.mediacccplayer.core.StreamPage
import org.gpkvt.mediacccplayer.core.Talk

/** The talks of a speaker at another congress. */
class Contribution(
    val congress: Congress,
    val programme: ProgrammeInterface,
    val talks: List<Talk>,
)

/** [complete] tells whether every congress could be searched. */
class Contributions(val congresses: List<Contribution>, val complete: Boolean)

/** The shared Rust core. The functions that load data block their thread. */
interface Backend {
    fun congresses(): List<Congress>

    fun programme(congress: Congress): ProgrammeInterface

    /** Searches [congresses] for talks of a speaker of [programme]. */
    fun contributions(
        programme: ProgrammeInterface,
        speaker: String,
        congresses: List<Congress>,
    ): Contributions

    fun recordings(guid: String): List<Recording>

    /** One page of gronkh.tv streams, counted from 1. */
    fun streams(query: String, page: Int): StreamPage

    /** A feed with videos. The scheme of its address is optional. */
    fun feed(address: String): Feed

    fun resumePosition(positionMs: Long, durationMs: Long): Long?
}
