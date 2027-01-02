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
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import org.gpkvt.mediacccplayer.Load
import org.gpkvt.mediacccplayer.OpenCongress
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.SpeakerTalks

@Composable
fun SpeakerScreen(congress: OpenCongress, guid: String, model: PlayerViewModel) {
    val profile = remember(guid) { congress.programme.speaker(guid) } ?: return
    val focus = rememberFocusMemory(profile.talks.firstOrNull()?.let(::talkKey))

    val elsewhere = model.elsewhere(congress, guid)
    LaunchedEffect(congress, guid) { model.searchElsewhere(congress, guid) }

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
            CardGrid(
                profile.talks.map { talkCard(it, congress, model) },
                focus,
                columns = 2,
            ) { elsewhere(elsewhere, focus, model) }
        }
    }
}

private fun LazyGridScope.elsewhere(
    talks: Load<SpeakerTalks>,
    focus: FocusMemory,
    model: PlayerViewModel,
) {
    fun note(text: @Composable () -> String) = item(span = { GridItemSpan(maxLineSpan) }) {
        Text(
            text(),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }

    when (talks) {
        Load.Loading -> note { stringResource(R.string.searching_other_congresses) }
        is Load.Failed -> note { stringResource(R.string.load_failed, talks.reason) }
        is Load.Ready -> {
            talks.value.congresses.forEach { elsewhere ->
                val congress = elsewhere.congress
                item(span = { GridItemSpan(maxLineSpan) }) {
                    Text(
                        listOfNotNull(congress.congress.year, congress.congress.title)
                            .joinToString(" · "),
                        modifier = Modifier.padding(top = 12.dp).semantics { heading() },
                        style = MaterialTheme.typography.titleMedium,
                    )
                }
                val cards = elsewhere.talks.map {
                    val card = talkCard(it, congress, model)
                    // The numbers of the talks start again at every congress.
                    card.copy(key = "${congress.congress.acronym}:${card.key}")
                }
                cards(cards, focus)
            }
            if (!talks.value.complete) {
                note { stringResource(R.string.some_congresses_not_searched) }
            } else if (talks.value.congresses.isEmpty()) {
                note { stringResource(R.string.no_talks_elsewhere) }
            }
        }
    }
}
