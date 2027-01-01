package de.gpkvt.mediacccplayer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.player_android.ArchiveConference
import uniffi.player_android.ArchiveException
import uniffi.player_android.fetchArchive

sealed interface ArchiveState {
    data object Loading : ArchiveState
    data class Loaded(val conferences: List<ArchiveConference>) : ArchiveState
    data class Failed(val reason: String) : ArchiveState
}

class ArchiveViewModel : ViewModel() {
    var state by mutableStateOf<ArchiveState>(ArchiveState.Loading)
        private set

    init {
        load()
    }

    fun load() {
        state = ArchiveState.Loading
        viewModelScope.launch {
            state = try {
                ArchiveState.Loaded(withContext(Dispatchers.IO) { fetchArchive() })
            } catch (error: ArchiveException.Load) {
                ArchiveState.Failed(error.reason)
            }
        }
    }
}
