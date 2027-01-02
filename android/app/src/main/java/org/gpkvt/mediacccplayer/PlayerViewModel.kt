package org.gpkvt.mediacccplayer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.gpkvt.mediacccplayer.core.Chapter
import org.gpkvt.mediacccplayer.core.Congress
import org.gpkvt.mediacccplayer.core.Day
import org.gpkvt.mediacccplayer.core.ProgrammeInterface
import org.gpkvt.mediacccplayer.core.Recording
import org.gpkvt.mediacccplayer.core.Stream
import org.gpkvt.mediacccplayer.core.Talk

sealed interface Load<out T> {
    data object Loading : Load<Nothing>

    data class Failed(val reason: String) : Load<Nothing>

    data class Ready<T>(val value: T) : Load<T>
}

/** A congress whose talks can be opened. */
open class OpenCongress(
    val congress: Congress,
    val programme: ProgrammeInterface,
    val title: String,
)

/** The selected congress. */
class LoadedCongress(
    congress: Congress,
    programme: ProgrammeInterface,
    title: String,
    val days: List<Day>,
    val recordingsOnly: Boolean,
    val recordingsUnavailable: Boolean,
) : OpenCongress(congress, programme, title)

/** Talks of a speaker at [congress], which is not the one of the profile. */
class TalksElsewhere(val congress: OpenCongress, val talks: List<Talk>)

/** [complete] tells whether every congress could be searched. */
class SpeakerTalks(val congresses: List<TalksElsewhere>, val complete: Boolean)

/** What the sidebar offers. */
enum class Source { GRONKH, FEEDS, CONGRESS }

sealed interface Screen {
    data object Home : Screen

    /** Searches the selected source. */
    data object Search : Screen

    data class StreamDetails(val stream: Stream) : Screen

    data class FeedVideoDetails(val entry: FeedEntry) : Screen

    data object AddFeed : Screen

    data class Details(val congress: OpenCongress, val talkId: UInt) : Screen

    data class SpeakerProfile(val congress: OpenCongress, val guid: String) : Screen

    data class Playback(
        val guid: String,
        val title: String,
        val recordings: List<Recording>,
        val version: Int,
        val startMs: Long,
        val chapters: List<Chapter> = emptyList(),
    ) : Screen
}

private const val ONLY_RECORDED = "only_recorded"
private const val SOURCE = "source"

/** Only read, as older versions had just these two sources. */
private const val GRONKH_SELECTED = "gronkh_selected"

class PlayerViewModel(private val player: PlayerApplication) : ViewModel() {
    private val backend = player.backend
    val history = player.history

    var congresses: Load<List<Congress>> by mutableStateOf(Load.Loading)
        private set
    var selectedCongress: Congress? by mutableStateOf(null)
        private set

    /** The choice is remembered. */
    var source: Source by mutableStateOf(storedSource())
        private set
    val streams = StreamArchive(viewModelScope, backend)
    val feeds = FeedLibrary(viewModelScope, backend, player.savedFeeds)

    var loaded: Load<LoadedCongress> by mutableStateOf(Load.Loading)
        private set

    /** Most sessions have no recording, so the choice to hide them is remembered. */
    var onlyRecorded: Boolean by mutableStateOf(player.settings.getBoolean(ONLY_RECORDED, false))
        private set

    /** The screens from Home to the visible one, each with a unique key for its state. */
    private val stack = mutableStateListOf(0 to (Screen.Home as Screen))
    private var nextKey = 1
    private var congressJob: Job? = null

    /** By programme and speaker. They stay, so that going back keeps the place. */
    private val talksElsewhere =
        mutableStateMapOf<Pair<ProgrammeInterface, String>, Load<SpeakerTalks>>()

    val current: Pair<Int, Screen> get() = stack.last()
    val isHome: Boolean get() = stack.size == 1

    init {
        loadCongresses()
        when (source) {
            Source.GRONKH -> selectGronkh()
            Source.FEEDS -> selectFeeds()
            Source.CONGRESS -> Unit
        }
    }

    fun loadCongresses() {
        congresses = Load.Loading
        viewModelScope.launch {
            congresses = load { backend.congresses() }
            val newest = (congresses as? Load.Ready)?.value?.firstOrNull()
            if (newest != null && source == Source.CONGRESS) selectCongress(newest)
        }
    }

    /** Replaces a selection that is still loading, so its result is never shown. */
    fun selectCongress(congress: Congress) {
        val current = (loaded as? Load.Ready)?.value
        select(Source.CONGRESS)
        if (current?.congress == congress) return
        congressJob?.cancel()
        selectedCongress = congress
        loaded = Load.Loading
        congressJob = viewModelScope.launch {
            loaded = load {
                val programme = backend.programme(congress)
                LoadedCongress(
                    congress = congress,
                    programme = programme,
                    days = programme.days(),
                    title = programme.title(),
                    recordingsOnly = programme.recordingsOnly(),
                    recordingsUnavailable = programme.recordingsUnavailable(),
                )
            }
        }
    }

    fun selectGronkh() {
        select(Source.GRONKH)
        if (streams.streams.isEmpty()) streams.loadMore()
    }

    fun selectFeeds() {
        select(Source.FEEDS)
        feeds.load()
    }

    private fun select(selected: Source) {
        source = selected
        player.settings.edit { putString(SOURCE, selected.name) }
    }

    private fun storedSource(): Source {
        val name = player.settings.getString(SOURCE, null)
        return Source.entries.find { it.name == name }
            ?: if (player.settings.getBoolean(GRONKH_SELECTED, false)) Source.GRONKH else Source.CONGRESS
    }

    suspend fun searchStreams(query: String): Load<List<Stream>> =
        load { backend.streams(query, 1).streams }

    fun toggleOnlyRecorded() {
        onlyRecorded = !onlyRecorded
        player.settings.edit { putBoolean(ONLY_RECORDED, onlyRecorded) }
    }

    suspend fun recordings(guid: String): Load<List<Recording>> = load { backend.recordings(guid) }

    /** The talks of a speaker at other congresses, once [searchElsewhere] finds them. */
    fun elsewhere(congress: OpenCongress, speaker: String): Load<SpeakerTalks> =
        talksElsewhere[congress.programme to speaker] ?: Load.Loading

    /** Searches again if the last search was not complete. */
    fun searchElsewhere(congress: OpenCongress, speaker: String) {
        val key = congress.programme to speaker
        val known = talksElsewhere[key]
        if (known == Load.Loading || known is Load.Ready && known.value.complete) return

        val all = (congresses as? Load.Ready)?.value.orEmpty()
        if (known !is Load.Ready) talksElsewhere[key] = Load.Loading
        viewModelScope.launch {
            talksElsewhere[key] = load {
                val found = backend.contributions(congress.programme, speaker, all)
                SpeakerTalks(
                    found.congresses.map {
                        val title = it.programme.title()
                        TalksElsewhere(OpenCongress(it.congress, it.programme, title), it.talks)
                    },
                    found.complete,
                )
            }
        }
    }

    fun open(screen: Screen) {
        stack += nextKey++ to screen
    }

    fun back() {
        if (!isHome) stack.removeAt(stack.lastIndex)
    }

    private suspend fun <T> load(block: () -> T): Load<T> = try {
        Load.Ready(withContext(Dispatchers.IO) { block() })
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (error: Exception) {
        Load.Failed(error.message ?: error.toString())
    }
}
