package org.gpkvt.mediacccplayer.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Button
import androidx.tv.material3.Card
import androidx.tv.material3.CardDefaults
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import coil3.compose.AsyncImage
import org.gpkvt.mediacccplayer.FeedEntry
import org.gpkvt.mediacccplayer.OpenCongress
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.Screen
import org.gpkvt.mediacccplayer.core.Availability
import org.gpkvt.mediacccplayer.core.Stream
import org.gpkvt.mediacccplayer.core.Talk

/** What a card shows, whatever source it comes from. */
data class CardItem(
    val key: String,
    val title: String,
    val line1: String,
    val line2: String,
    /** Shown in place of a missing image. */
    val placeholder: String = "",
    val imageUrl: String? = null,
    val recorded: Boolean = true,
    val watched: Float? = null,
    val onOpen: () -> Unit,
)

fun talkKey(talk: Talk) = "talk:${talk.id}"

fun streamKey(stream: Stream) = "stream:${stream.id}"

fun feedVideoKey(entry: FeedEntry) = "video:${entry.key}"

fun talkCard(talk: Talk, congress: OpenCongress, model: PlayerViewModel) = CardItem(
    key = talkKey(talk),
    title = talk.title,
    line1 = listOfNotNull(talk.time, talk.room).joinToString(" · "),
    line2 = talk.speakers,
    placeholder = talk.track.orEmpty(),
    imageUrl = talk.thumbnailUrl,
    recorded = talk.availability != Availability.NOT_RELEASED,
    watched = talk.guid?.let(model.history::fraction),
    onOpen = { model.open(Screen.Details(congress, talk.id)) },
)

fun streamCard(stream: Stream, model: PlayerViewModel) = CardItem(
    key = streamKey(stream),
    title = stream.title,
    line1 = listOfNotNull(stream.date?.let(::formatDate), formatTime(stream.durationMs))
        .joinToString(" · "),
    line2 = stream.chapters.map { it.title }.distinct().joinToString(),
    imageUrl = stream.thumbnailUrl,
    watched = model.history.fraction(stream.id),
    onOpen = { model.open(Screen.StreamDetails(stream)) },
)

fun feedVideoCard(entry: FeedEntry, model: PlayerViewModel) = CardItem(
    key = feedVideoKey(entry),
    title = entry.video.title,
    line1 = listOfNotNull(
        entry.video.date?.let(::formatDate),
        entry.video.durationMs.takeIf { it > 0 }?.let(::formatTime),
    ).joinToString(" · "),
    line2 = entry.feed.title,
    imageUrl = entry.video.thumbnailUrl,
    watched = model.history.fraction(entry.key),
    onOpen = { model.open(Screen.FeedVideoDetails(entry)) },
)

@Composable
fun CardGrid(
    cards: List<CardItem>,
    focus: FocusMemory,
    modifier: Modifier = Modifier,
    columns: Int = 3,
    state: LazyGridState = rememberLazyGridState(),
    more: LazyGridScope.() -> Unit = {},
) {
    LazyVerticalGrid(
        columns = GridCells.Fixed(columns),
        modifier = modifier,
        state = state,
        // Leaves room for the focused card, which grows.
        contentPadding = PaddingValues(
            start = 12.dp,
            top = 12.dp,
            end = OverscanHorizontal,
            bottom = OverscanVertical,
        ),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        cards(cards, focus)
        more()
    }
}

fun LazyGridScope.cards(cards: List<CardItem>, focus: FocusMemory) {
    items(cards, key = { it.key }) { card ->
        VideoCard(card, Modifier.remembersFocus(focus, card.key))
    }
}

@Composable
private fun VideoCard(card: CardItem, modifier: Modifier = Modifier) {
    Card(
        onClick = card.onOpen,
        modifier = modifier.fillMaxWidth(),
        scale = CardDefaults.scale(focusedScale = 1.05f),
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(104.dp)
                .background(MaterialTheme.colorScheme.secondaryContainer),
        ) {
            Text(
                text = card.placeholder,
                modifier = Modifier.align(Alignment.Center).padding(12.dp),
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            AsyncImage(
                model = card.imageUrl,
                contentDescription = null,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.Crop,
            )
            if (!card.recorded) {
                Text(
                    text = stringResource(R.string.not_recorded),
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(6.dp)
                        .background(Color(0xCC0E1116), RoundedCornerShape(4.dp))
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }
            if (card.watched != null) {
                ProgressLine(card.watched, Modifier.align(Alignment.BottomStart))
            }
        }
        Column(Modifier.padding(10.dp)) {
            Text(
                text = card.title,
                style = MaterialTheme.typography.titleSmall,
                minLines = 2,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = card.line1,
                modifier = Modifier.padding(top = 4.dp),
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = card.line2,
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
fun ProgressLine(fraction: Float, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().height(4.dp).background(Color(0x66FFFFFF))) {
        Box(
            Modifier
                .fillMaxWidth(fraction.coerceIn(0f, 1f))
                .height(4.dp)
                .background(MaterialTheme.colorScheme.primary),
        )
    }
}

/** A paragraph that takes the focus, so that the remote can scroll to it. */
@Composable
fun ReadingBlock(text: String, modifier: Modifier = Modifier) {
    val interactions = remember { MutableInteractionSource() }
    val focused by interactions.collectIsFocusedAsState()
    val shape = RoundedCornerShape(8.dp)
    Text(
        text = text,
        modifier = modifier
            .fillMaxWidth()
            .border(
                1.dp,
                if (focused) MaterialTheme.colorScheme.primary else Color.Transparent,
                shape,
            )
            .focusable(interactionSource = interactions)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        style = MaterialTheme.typography.bodyLarge,
    )
}

@Composable
fun Message(text: String, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxSize().padding(OverscanHorizontal), contentAlignment = Alignment.Center) {
        Text(text, style = MaterialTheme.typography.titleMedium)
    }
}

@Composable
fun LoadError(
    reason: String,
    focus: FocusMemory,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxSize().padding(OverscanHorizontal),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            stringResource(R.string.load_failed, reason),
            style = MaterialTheme.typography.titleMedium,
        )
        Button(onClick = onRetry, modifier = Modifier.remembersFocus(focus, "retry")) {
            Text(stringResource(R.string.retry))
        }
    }
}
