package org.gpkvt.mediacccplayer.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Button
import androidx.tv.material3.ListItem
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text
import coil3.compose.AsyncImage
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.Screen
import org.gpkvt.mediacccplayer.core.Recording
import org.gpkvt.mediacccplayer.core.Stream

/** A gronkh.tv stream. Streams run for hours, so each chapter can be started. */
@Composable
fun StreamScreen(stream: Stream, model: PlayerViewModel) {
    val focus = rememberFocusMemory("play")
    val resumeAt = model.history.resumeAt(stream.id)
    val play = { startMs: Long ->
        model.open(
            Screen.Playback(
                guid = stream.id,
                title = stream.title,
                recordings = listOf(
                    Recording(
                        url = stream.playlistUrl,
                        mimeType = HLS,
                        audioOnly = false,
                        languages = emptyList(),
                        width = null,
                        height = null,
                    ),
                ),
                version = 0,
                startMs = startMs,
                chapters = stream.chapters,
            ),
        )
    }

    Row(Modifier.fillMaxSize()) {
        Column(
            Modifier
                .weight(1f)
                .padding(start = OverscanHorizontal, top = OverscanVertical, end = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            AsyncImage(
                model = stream.thumbnailUrl,
                contentDescription = null,
                modifier = Modifier
                    .fillMaxWidth(0.8f)
                    .aspectRatio(16f / 9f)
                    .clip(RoundedCornerShape(8.dp)),
                contentScale = ContentScale.Crop,
            )
            Text(stream.title, style = MaterialTheme.typography.headlineSmall, maxLines = 3)
            Text(
                listOfNotNull(
                    stringResource(R.string.gronkh),
                    stream.episode?.let { "#$it" },
                    stream.date?.let(::formatDate),
                    formatTime(stream.durationMs),
                ).joinToString(" · "),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Button(
                    onClick = { play(resumeAt ?: 0) },
                    modifier = Modifier.remembersFocus(focus, "play"),
                ) {
                    Text(
                        resumeAt?.let { stringResource(R.string.resume_at, formatTime(it)) }
                            ?: stringResource(R.string.play),
                    )
                }
                if (resumeAt != null) {
                    OutlinedButton(
                        onClick = { play(0) },
                        modifier = Modifier.remembersFocus(focus, "restart"),
                    ) { Text(stringResource(R.string.start_over)) }
                }
            }
        }
        LazyColumn(
            modifier = Modifier.weight(1f).fillMaxHeight(),
            contentPadding = PaddingValues(
                start = 12.dp,
                top = OverscanVertical,
                end = OverscanHorizontal,
                bottom = OverscanVertical,
            ),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            item {
                Text(
                    stringResource(R.string.chapters),
                    modifier = Modifier.padding(start = 16.dp, bottom = 8.dp),
                    style = MaterialTheme.typography.titleMedium,
                )
            }
            itemsIndexed(stream.chapters) { index, chapter ->
                ListItem(
                    selected = false,
                    onClick = { play(chapter.startMs) },
                    headlineContent = { Text(chapter.title) },
                    trailingContent = { Text(formatTime(chapter.startMs)) },
                    modifier = Modifier.remembersFocus(focus, "chapter:$index"),
                )
            }
        }
    }
}
