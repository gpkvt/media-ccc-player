package org.gpkvt.mediacccplayer.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import org.gpkvt.mediacccplayer.LoadedCongress
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.Screen

@Composable
fun SpeakerScreen(loaded: LoadedCongress, guid: String, model: PlayerViewModel) {
    val profile = remember(guid) { loaded.programme.speaker(guid) } ?: return
    val focus = rememberFocusMemory(profile.talks.firstOrNull()?.let(::talkKey))

    Row(Modifier.fillMaxSize()) {
        LazyColumn(
            modifier = Modifier.weight(1f).fillMaxHeight(),
            contentPadding = PaddingValues(
                start = OverscanHorizontal,
                top = OverscanVertical,
                end = 12.dp,
                bottom = OverscanVertical,
            ),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            item {
                Text(
                    profile.name,
                    modifier = Modifier.padding(start = 12.dp, bottom = 12.dp),
                    style = MaterialTheme.typography.headlineMedium,
                )
            }
            items(profile.biography?.let(::readingBlocks).orEmpty()) { ReadingBlock(it) }
        }
        Column(Modifier.weight(1f)) {
            Text(
                stringResource(R.string.talks_and_contributions),
                modifier = Modifier.padding(start = 12.dp, top = OverscanVertical),
                style = MaterialTheme.typography.titleMedium,
            )
            TalkGrid(
                talks = profile.talks,
                history = model.history,
                focus = focus,
                onOpen = { model.open(Screen.Details(it.id)) },
                columns = 2,
            )
        }
    }
}
