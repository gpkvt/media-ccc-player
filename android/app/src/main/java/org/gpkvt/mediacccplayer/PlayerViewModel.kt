package org.gpkvt.mediacccplayer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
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

sealed interface Load<out T> {
    data object Loading : Load<Nothing>

    data class Failed(val reason: String) : Load<Nothing>

    data class Ready<T>(val value: T) : Load<T>
}

/** A loaded congress. */
class LoadedCongress(
    val congress: Congress,
    val programme: ProgrammeInterface,
    val days: List<Day>,
    val title: String,
    val recordingsOnly: Boolean,
    val recordingsUnavailable: Boolean,
)

sealed interface Screen {
    data object Home : Screen

    /** Searches the selected source. */
    data object Search : Screen

    data class StreamDetails(val stream: Stream) : Screen

    data class Details(val talkId: UInt) : Screen

    data class SpeakerProfile(val guid: String) : Screen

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
private const val GRONKH_SELECTED = "gronkh_selected"

class PlayerViewModel(private val player: PlayerApplication) : ViewModel() {
    private val backend = player.backend
    val history = player.history

    var congresses: Load<List<Congress>> by mutableStateOf(Load.Loading)
        private set
    var selectedCongress: Congress? by mutableStateOf(null)
        private set

    /** gronkh.tv is selected instead of a congress. The choice is remembered. */
    var gronkhSelected: Boolean by mutableStateOf(
        player.settings.getBoolean(GRONKH_SELECTED, false),
    )
        private set
    val streams = StreamArchive(viewModelScope, backend)

    var loaded: Load<LoadedCongress> by mutableStateOf(Load.Loading)
        private set

    /** Most sessions have no recording, so the choice to hide them is remembered. */
    var onlyRecorded: Boolean by mutableStateOf(player.settings.getBoolean(ONLY_RECORDED, false))
        private set

    /** The screens from Home to the visible one, each with a unique key for its state. */
    private val stack = mutableStateListOf(0 to (Screen.Home as Screen))
    private var nextKey = 1
    private var congressJob: Job? = null

    val current: Pair<Int, Screen> get() = stack.last()
    val isHome: Boolean get() = stack.size == 1

    init {
        loadCongresses()
        if (gronkhSelected) selectGronkh()
    }

    fun loadCongresses() {
        congresses = Load.Loading
        viewModelScope.launch {
            congresses = load { backend.congresses() }
            val newest = (congresses as? Load.Ready)?.value?.firstOrNull()
            if (newest != null && !gronkhSelected) selectCongress(newest)
        }
    }

    /** Replaces a selection that is still loading, so its result is never shown. */
    fun selectCongress(congress: Congress) {
        val current = (loaded as? Load.Ready)?.value
        if (current?.congress == congress) {
            selectGronkh(false)
            return
        }
        selectGronkh(false)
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
        selectGronkh(true)
        if (streams.streams.isEmpty()) streams.loadMore()
    }

    private fun selectGronkh(selected: Boolean) {
        gronkhSelected = selected
        player.settings.edit { putBoolean(GRONKH_SELECTED, selected) }
    }

    suspend fun searchStreams(query: String): Load<List<Stream>> =
        load { backend.streams(query, 1).streams }

    fun toggleOnlyRecorded() {
        onlyRecorded = !onlyRecorded
        player.settings.edit { putBoolean(ONLY_RECORDED, onlyRecorded) }
    }

    suspend fun recordings(guid: String): Load<List<Recording>> = load { backend.recordings(guid) }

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
