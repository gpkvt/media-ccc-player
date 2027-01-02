package org.gpkvt.mediacccplayer.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.tv.material3.Button
import androidx.tv.material3.ListItem
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.OutlinedButtonDefaults
import androidx.tv.material3.Surface
import androidx.tv.material3.Text
import coil3.compose.AsyncImage
import java.util.Locale
import org.gpkvt.mediacccplayer.Load
import org.gpkvt.mediacccplayer.OpenCongress
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.Screen
import org.gpkvt.mediacccplayer.core.Availability
import org.gpkvt.mediacccplayer.core.Recording
import org.gpkvt.mediacccplayer.core.Speaker
import org.gpkvt.mediacccplayer.core.TalkDetails

@Composable
fun DetailsScreen(congress: OpenCongress, talkId: UInt, model: PlayerViewModel) {
    val details = remember(talkId) {
        congress.programme.details(talkId, Locale.getDefault().language)
    } ?: return
    val focus = rememberFocusMemory()
    val guid = details.talk.guid

    // The list forgets items that scroll away, so their state is kept here.
    var attempt by remember { mutableIntStateOf(0) }
    var recordings by remember { mutableStateOf<Load<List<Recording>>>(Load.Loading) }
    LaunchedEffect(attempt) {
        recordings = if (guid == null || details.talk.availability == Availability.NOT_RELEASED) {
            Load.Ready(emptyList())
        } else {
            recordings = Load.Loading
            model.recordings(guid)
        }
    }

    // The first focus goes to the most useful thing that exists. Later the
    // user's place counts, for example after playback.
    var settled by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(recordings) {
        if (settled) return@LaunchedEffect
        settled = recordings is Load.Ready
        focus.wanted = when (val current = recordings) {
            Load.Loading -> null
            is Load.Failed -> "retry"
            is Load.Ready -> when {
                current.value.isNotEmpty() -> "play"
                details.speakers.any { it.guid != null } ->
                    "speaker:${details.speakers.indexOfFirst { it.guid != null }}"
                else -> "text:0"
            }
        }
    }

    Row(Modifier.fillMaxSize()) {
        LazyColumn(
            modifier = Modifier.weight(1f).fillMaxHeight(),
            contentPadding = PaddingValues(
                start = OverscanHorizontal - 12.dp,
                top = OverscanVertical,
                end = 24.dp,
                bottom = OverscanVertical,
            ),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            item { Heading(details, congress.title) }
            item { PlaybackButtons(details, recordings, { attempt++ }, model, focus) }
            if (details.speakers.isNotEmpty()) {
                item { Speakers(details.speakers, congress, model, focus) }
            }
            val text = listOfNotNull(details.abstractText, details.description)
                .distinct()
                .flatMap(::readingBlocks)
            itemsIndexed(text) { index, block ->
                ReadingBlock(block, Modifier.remembersFocus(focus, "text:$index"))
            }
        }
        if (details.posterUrl != null) {
            Box(Modifier.width(340.dp).padding(top = OverscanVertical, end = OverscanHorizontal)) {
                AsyncImage(
                    model = details.posterUrl,
                    contentDescription = null,
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(16f / 9f)
                        .clip(RoundedCornerShape(8.dp)),
                    contentScale = ContentScale.Crop,
                )
            }
        }
    }
}

@Composable
private fun Heading(details: TalkDetails, congressTitle: String) {
    val talk = details.talk
    Column(Modifier.padding(horizontal = 12.dp)) {
        Text(talk.title, style = MaterialTheme.typography.headlineMedium)
        talk.subtitle?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
        Text(
            listOfNotNull(
                congressTitle,
                details.date?.let(::formatDate),
                talk.time,
                talk.room,
                talk.track,
                details.languages.joinToString { languageName(it) }.ifEmpty { null },
            ).joinToString(" · "),
            modifier = Modifier.padding(top = 6.dp),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun PlaybackButtons(
    details: TalkDetails,
    recordings: Load<List<Recording>>,
    onRetry: () -> Unit,
    model: PlayerViewModel,
    focus: FocusMemory,
) {
    val guid = details.talk.guid
    var version by rememberSaveable { mutableIntStateOf(0) }
    var choosing by remember { mutableStateOf(false) }

    val modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)
    when (recordings) {
        Load.Loading -> Text(stringResource(R.string.loading_recordings), modifier)
        is Load.Failed -> Row(
            modifier,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Button(
                onClick = onRetry,
                modifier = Modifier.remembersFocus(focus, "retry"),
            ) { Text(stringResource(R.string.retry)) }
            Text(stringResource(R.string.load_failed, recordings.reason), maxLines = 2)
        }
        is Load.Ready -> if (guid == null || recordings.value.isEmpty()) {
            Text(stringResource(R.string.no_recording_available), modifier)
        } else {
            val selected = version.coerceIn(recordings.value.indices)
            val play = { startMs: Long ->
                model.open(
                    Screen.Playback(guid, details.talk.title, recordings.value, selected, startMs),
                )
            }
            val resumeAt = model.history.resumeAt(guid)
            val playButton = remember { FocusRequester() }
            LazyRow(
                // Returning from the text leads to the button used last, at first Play.
                modifier = Modifier.fillMaxWidth().focusRestorer(playButton),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                item {
                    Button(
                        onClick = { play(resumeAt ?: 0) },
                        modifier = Modifier
                            .focusRequester(playButton)
                            .remembersFocus(focus, "play"),
                    ) {
                        Text(
                            resumeAt?.let { stringResource(R.string.resume_at, formatTime(it)) }
                                ?: stringResource(R.string.play),
                        )
                    }
                }
                if (resumeAt != null) {
                    item {
                        OutlinedButton(
                            onClick = { play(0) },
                            modifier = Modifier.remembersFocus(focus, "restart"),
                        ) { Text(stringResource(R.string.start_over)) }
                    }
                }
                if (recordings.value.size > 1) {
                    item {
                        OutlinedButton(
                            onClick = { choosing = true },
                            modifier = Modifier.remembersFocus(focus, "version"),
                            // It is wide, so the usual growth would cover its neighbour.
                            scale = OutlinedButtonDefaults.scale(focusedScale = 1.02f),
                        ) {
                            val label = recordings.value[selected]
                                .label(stringResource(R.string.audio_only))
                            Text(stringResource(R.string.version, label))
                        }
                    }
                }
            }
            if (choosing) {
                VersionDialog(
                    recordings = recordings.value,
                    selected = selected,
                    onSelect = {
                        version = it
                        choosing = false
                    },
                    onDismiss = { choosing = false },
                )
            }
        }
    }
}

@Composable
private fun VersionDialog(
    recordings: List<Recording>,
    selected: Int,
    onSelect: (Int) -> Unit,
    onDismiss: () -> Unit,
) {
    val focus = rememberFocusMemory("version:$selected")
    Dialog(onDismissRequest = onDismiss) {
        Surface(Modifier.width(480.dp), shape = RoundedCornerShape(12.dp)) {
            LazyColumn(contentPadding = PaddingValues(16.dp)) {
                itemsIndexed(recordings) { index, recording ->
                    ListItem(
                        selected = index == selected,
                        onClick = { onSelect(index) },
                        headlineContent = {
                            Text(recording.label(stringResource(R.string.audio_only)))
                        },
                        modifier = Modifier.remembersFocus(focus, "version:$index"),
                    )
                }
            }
        }
    }
}

@Composable
private fun Speakers(
    speakers: List<Speaker>,
    congress: OpenCongress,
    model: PlayerViewModel,
    focus: FocusMemory,
) {
    LazyRow(
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        itemsIndexed(speakers) { index, speaker ->
            val guid = speaker.guid
            if (guid == null) {
                Text(speaker.name, Modifier.padding(horizontal = 8.dp))
            } else {
                OutlinedButton(
                    onClick = { model.open(Screen.SpeakerProfile(congress, guid)) },
                    modifier = Modifier.remembersFocus(focus, "speaker:$index"),
                ) { Text(speaker.name) }
            }
        }
    }
}
