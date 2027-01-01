package org.gpkvt.mediacccplayer

import org.gpkvt.mediacccplayer.core.Congress
import org.gpkvt.mediacccplayer.core.ProgrammeInterface
import org.gpkvt.mediacccplayer.core.Recording
import org.gpkvt.mediacccplayer.core.StreamPage

/** The shared Rust core. The functions that load data block their thread. */
interface Backend {
    fun congresses(): List<Congress>

    fun programme(congress: Congress): ProgrammeInterface

    fun recordings(guid: String): List<Recording>

    /** One page of gronkh.tv streams, counted from 1. */
    fun streams(query: String, page: Int): StreamPage

    fun resumePosition(positionMs: Long, durationMs: Long): Long?
}
