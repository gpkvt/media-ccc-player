package org.gpkvt.mediacccplayer

import java.util.concurrent.CountDownLatch
import org.gpkvt.mediacccplayer.core.Availability
import org.gpkvt.mediacccplayer.core.Chapter
import org.gpkvt.mediacccplayer.core.Congress
import org.gpkvt.mediacccplayer.core.Day
import org.gpkvt.mediacccplayer.core.Feed
import org.gpkvt.mediacccplayer.core.FeedVideo
import org.gpkvt.mediacccplayer.core.ProgrammeInterface
import org.gpkvt.mediacccplayer.core.Recording
import org.gpkvt.mediacccplayer.core.Speaker
import org.gpkvt.mediacccplayer.core.SpeakerProfile
import org.gpkvt.mediacccplayer.core.Stream
import org.gpkvt.mediacccplayer.core.StreamPage
import org.gpkvt.mediacccplayer.core.Talk
import org.gpkvt.mediacccplayer.core.TalkDetails

class FakeApplication : PlayerApplication() {
    override val backend = FakeBackend()
}

/** Two congresses, one of them in two parts, with two days of twelve talks. Every third talk has no recording. */
class FakeBackend : Backend {
    @Volatile var failing = false

    /** Holds back programmes until it opens. */
    @Volatile var gate: CountDownLatch? = null

    override fun congresses() = loading {
        listOf("40c3" to 2026, "39c3" to 2025, "39c3-meta" to 2025).map { (acronym, year) ->
            Congress(acronym, acronym.uppercase(), year, emptyList())
        }
    }

    override fun programme(congress: Congress) = loading {
        gate?.await()
        FakeProgramme(congress.title)
    }

    /** Everyone also gave two talks at the other congress. */
    override fun contributions(
        programme: ProgrammeInterface,
        speaker: String,
        congresses: List<Congress>,
    ) = loading {
        val other = congresses.first { it.title != programme.title() }
        val talks = FakeProgramme(other.title, "${other.title} talk")
        Contributions(listOf(Contribution(other, talks, talks.search("").take(2))), true)
    }

    override fun recordings(guid: String) = loading {
        listOf(
            Recording("https://example.invalid/a.mp4", "video/mp4", false, listOf("deu", "eng"), 1920u, 1080u),
            Recording("https://example.invalid/a.mp3", "audio/mpeg", true, listOf("deu"), null, null),
        )
    }

    /** Two pages of fifteen streams. A query finds the stream with that title. */
    override fun streams(query: String, page: Int) = loading {
        val all = List(30) { index ->
            Stream(
                id = "stream-$index",
                title = "Stream $index",
                episode = "${100 - index}",
                date = "2026-12-20",
                durationMs = 36_000_000,
                thumbnailUrl = null,
                playlistUrl = "https://example.invalid/playlist",
                chapters = listOf(Chapter("Just Chatting", 0), Chapter("Some Game", 9_153_000)),
            )
        }
        val found = all.filter { it.title.contains(query) }
        StreamPage(found.drop((page - 1) * 15).take(15), hasMore = found.size > page * 15)
    }

    /** Each feed has 150 videos with the same IDs as every other feed. */
    override fun feed(address: String) = loading {
        val name = address.substringAfterLast('/')
        val videos = List(150) { index ->
            FeedVideo(
                id = "$index",
                title = "$name $index",
                published = 1_800_000_000L - index * 86_400L,
                date = "2026-12-20",
                durationMs = 60_000,
                description = "About $name $index.",
                thumbnailUrl = null,
                url = "https://example.invalid/$index.mp4",
                isHls = false,
            )
        }
        Feed(url = "https://$address", title = "Feed $name", videos = videos)
    }

    override fun resumePosition(positionMs: Long, durationMs: Long) =
        positionMs.takeIf { it in 30_000..(durationMs - 30_000) }

    private fun <T> loading(block: () -> T): T =
        if (failing) throw IllegalStateException("offline") else block()
}

class FakeProgramme(private val name: String, talk: String = "Talk") : ProgrammeInterface {
    private val talks = List(24) { index ->
        Talk(
            id = index.toUInt(),
            guid = "guid-$index",
            title = "$talk $index",
            subtitle = null,
            time = "%02d:00–%02d:45".format(10 + index % 12, 10 + index % 12),
            room = "Saal ${index % 3 + 1}",
            track = "Security",
            speakers = "Ada",
            thumbnailUrl = null,
            availability = if (index % 3 == 2) Availability.NOT_RELEASED else Availability.RELEASED,
        )
    }

    override fun title() = name

    override fun recordingsOnly() = false

    override fun recordingsUnavailable() = false

    override fun days() = listOf(
        Day(1u, "2026-12-27", talks.take(12)),
        Day(2u, "2026-12-28", talks.drop(12)),
    )

    override fun search(query: String) = talks.filter { it.title.endsWith(query) }

    override fun details(id: UInt, language: String) = TalkDetails(
        talk = talks[id.toInt()],
        date = "2026-12-27",
        languages = listOf("deu"),
        speakers = listOf(Speaker("ada", "Ada"), Speaker(null, "Bob")),
        abstractText = "About this talk.",
        description = List(8) { "Paragraph $it. ".repeat(20) }.joinToString("\n\n"),
        posterUrl = null,
    )

    override fun speaker(guid: String) = SpeakerProfile("Ada", "Ada writes programs.", talks.take(5))
}
