package org.gpkvt.mediacccplayer

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Modifier
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import org.gpkvt.mediacccplayer.ui.AddFeedScreen
import org.gpkvt.mediacccplayer.ui.DetailsScreen
import org.gpkvt.mediacccplayer.ui.FeedSearch
import org.gpkvt.mediacccplayer.ui.FeedVideoScreen
import org.gpkvt.mediacccplayer.ui.HomeScreen
import org.gpkvt.mediacccplayer.ui.PlaybackScreen
import org.gpkvt.mediacccplayer.ui.PlayerTheme
import org.gpkvt.mediacccplayer.ui.SpeakerScreen
import org.gpkvt.mediacccplayer.ui.StreamScreen
import org.gpkvt.mediacccplayer.ui.StreamSearch
import org.gpkvt.mediacccplayer.ui.TalkSearch
import org.gpkvt.mediacccplayer.ui.focusableAfterFirstFrame

class MainActivity : ComponentActivity() {
    private val model: PlayerViewModel by viewModels {
        viewModelFactory { initializer { PlayerViewModel(application as PlayerApplication) } }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            PlayerTheme { PlayerApp(model) }
        }
    }
}

@Composable
private fun PlayerApp(model: PlayerViewModel) {
    val (key, screen) = model.current
    val states = rememberSaveableStateHolder()

    // Forget the state of screens that were left with Back.
    val shown = remember { mutableStateListOf<Int>() }
    LaunchedEffect(key) {
        shown.filter { it > key }.forEach(states::removeState)
        shown.removeAll { it > key }
        if (key !in shown) shown += key
    }

    BackHandler(enabled = !model.isHome, onBack = model::back)

    states.SaveableStateProvider(key) {
        val congress = (model.loaded as? Load.Ready)?.value
        if (screen is Screen.Playback) {
            PlaybackScreen(
                playback = screen,
                history = model.history,
                onClose = model::back,
            )
            return@SaveableStateProvider
        }
        Box(Modifier.fillMaxSize().focusableAfterFirstFrame()) {
            when {
                screen is Screen.StreamDetails -> StreamScreen(screen.stream, model)
                screen is Screen.FeedVideoDetails -> FeedVideoScreen(screen.entry, model)
                screen is Screen.AddFeed -> AddFeedScreen(model)
                screen is Screen.Details -> DetailsScreen(screen.congress, screen.talkId, model)
                screen is Screen.SpeakerProfile -> SpeakerScreen(screen.congress, screen.guid, model)
                screen is Screen.Search && model.source == Source.GRONKH -> StreamSearch(model)
                screen is Screen.Search && model.source == Source.FEEDS -> FeedSearch(model)
                congress == null || screen is Screen.Home -> HomeScreen(model)
                screen is Screen.Search -> TalkSearch(congress, model)
            }
        }
    }
}
