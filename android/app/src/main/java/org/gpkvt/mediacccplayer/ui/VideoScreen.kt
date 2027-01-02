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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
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
import org.gpkvt.mediacccplayer.FeedEntry
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.Screen
import org.gpkvt.mediacccplayer.core.Chapter
import org.gpkvt.mediacccplayer.core.Recording
import org.gpkvt.mediacccplayer.core.Stream

/** What the screen of a video shows, whatever source it comes from. */
private class Video(
    /** Identifies the video in the watch history. */
    val id: String,
    val title: String,
    val info: String,
    val imageUrl: String?,
    val url: String,
    val mimeType: String,
    /** Streams run for hours, so each chapter can be started. */
    val chapters: List<Chapter> = emptyList(),
    val description: String = "",
)

@Composable
fun StreamScreen(stream: Stream, model: PlayerViewModel) = VideoScreen(
    Video(
        id = stream.id,
        title = stream.title,
        info = listOfNotNull(
            stringResource(R.string.gronkh),
            stream.episode?.let { "#$it" },
            stream.date?.let(::formatDate),
            formatTime(stream.durationMs),
        ).joinToString(" · "),
        imageUrl = stream.thumbnailUrl,
        url = stream.playlistUrl,
        mimeType = HLS,
        chapters = stream.chapters,
    ),
    model,
)

@Composable
fun FeedVideoScreen(entry: FeedEntry, model: PlayerViewModel) = VideoScreen(
    Video(
        id = entry.key,
        title = entry.video.title,
        info = listOfNotNull(
            entry.feed.title,
            entry.video.date?.let(::formatDate),
            entry.video.durationMs.takeIf { it > 0 }?.let(::formatTime),
        ).joinToString(" · "),
        imageUrl = entry.video.thumbnailUrl,
        url = entry.video.url,
        mimeType = if (entry.video.isHls) HLS else "video/*",
        description = entry.video.description.orEmpty(),
    ),
    model,
)

@Composable
private fun VideoScreen(video: Video, model: PlayerViewModel) {
    val focus = rememberFocusMemory("play")
    val resumeAt = model.history.resumeAt(video.id)
    val description = remember(video.description) { readingBlocks(video.description) }
    val play = { startMs: Long ->
        model.open(
            Screen.Playback(
                guid = video.id,
                title = video.title,
                recordings = listOf(
                    Recording(
                        url = video.url,
                        mimeType = video.mimeType,
                        audioOnly = false,
                        languages = emptyList(),
                        width = null,
                        height = null,
                    ),
                ),
                version = 0,
                startMs = startMs,
                chapters = video.chapters,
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
            if (video.imageUrl != null) {
                AsyncImage(
                    model = video.imageUrl,
                    contentDescription = null,
                    modifier = Modifier
                        .fillMaxWidth(0.8f)
                        .aspectRatio(16f / 9f)
                        .clip(RoundedCornerShape(8.dp)),
                    contentScale = ContentScale.Crop,
                )
            }
            Text(video.title, style = MaterialTheme.typography.headlineSmall, maxLines = 3)
            Text(
                video.info,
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
            if (video.chapters.isNotEmpty()) {
                item {
                    Text(
                        stringResource(R.string.chapters),
                        modifier = Modifier.padding(start = 16.dp, bottom = 8.dp),
                        style = MaterialTheme.typography.titleMedium,
                    )
                }
            }
            items(description) { ReadingBlock(it) }
            itemsIndexed(video.chapters) { index, chapter ->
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
