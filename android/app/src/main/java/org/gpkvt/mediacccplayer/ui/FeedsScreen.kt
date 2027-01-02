package org.gpkvt.mediacccplayer.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Button
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.FilterChip
import androidx.tv.material3.FilterChipDefaults
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text
import kotlinx.coroutines.launch
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.SavedFeed
import org.gpkvt.mediacccplayer.Screen

/** Feeds can have thousands of videos, so the cards are created in parts. */
private const val PART = 60

private const val ALL = "feed:"

private fun feedKey(feed: SavedFeed?) = ALL + feed?.url.orEmpty()

/** The videos of the feeds that the user added. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun Feeds(model: PlayerViewModel, focus: FocusMemory) {
    val library = model.feeds
    if (library.feeds.isEmpty()) {
        NoFeeds(model, focus)
        return
    }

    val selected = library.selected
    val entries by remember(library) { derivedStateOf { library.entries() } }
    val first = entries.firstOrNull()?.let { feedVideoKey(it) }
    val grid = key(selected) { rememberLazyGridState() }
    // Saved like the position in the grid, which would otherwise point to missing cards.
    var shown by key(selected) { rememberSaveable { mutableIntStateOf(PART) } }

    // Move on to the videos, unless the user went elsewhere while they loaded.
    LaunchedEffect(first, library.added) {
        val place = focus.wanted ?: focus.last
        if (first != null && (library.added || place == null || place == GRONKH || place == FEEDS)) {
            focus.wanted = first
            library.added = false
        }
    }
    LaunchedEffect(grid) {
        snapshotFlow { grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0 }
            .collect { if (it >= shown - 9) shown += PART }
    }

    val errors = library.errors.map { (title, reason) ->
        stringResource(R.string.feed_failed, title, reason)
    }
    BackToTop(grid, focus, target = feedKey(selected)) { gridModifier ->
        Column(Modifier.fillMaxSize()) {
            TitleBar(
                title = selected?.title ?: stringResource(R.string.feeds),
                notice = errors.joinToString(" · ").ifEmpty { null },
                model = model,
                focus = focus,
            ) {
                OutlinedButton(
                    onClick = { model.open(Screen.AddFeed) },
                    modifier = Modifier.remembersFocus(focus, "add"),
                ) { Text(stringResource(R.string.add_feed)) }
                OutlinedButton(
                    onClick = library::reload,
                    modifier = Modifier.remembersFocus(focus, "reload"),
                ) { Text(stringResource(R.string.reload)) }
                if (selected != null) RemoveButton(selected, model, focus)
            }
            FeedChips(model, focus)
            when {
                entries.isNotEmpty() -> CardGrid(
                    cards = entries.take(shown).map { feedVideoCard(it, model) },
                    focus = focus,
                    modifier = gridModifier.fillMaxSize(),
                    state = grid,
                )
                library.loading -> Message(
                    stringResource(R.string.loading_congress, stringResource(R.string.feeds)),
                )
                else -> Message(stringResource(R.string.feeds_unavailable))
            }
        }
    }
}

@Composable
private fun NoFeeds(model: PlayerViewModel, focus: FocusMemory) {
    LaunchedEffect(Unit) { focus.wanted = "add" }
    Column(
        modifier = Modifier.fillMaxSize().padding(OverscanHorizontal),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            stringResource(R.string.feeds_empty),
            style = MaterialTheme.typography.titleMedium,
        )
        Button(
            onClick = { model.open(Screen.AddFeed) },
            modifier = Modifier.remembersFocus(focus, "add"),
        ) { Text(stringResource(R.string.add_feed)) }
    }
}

/** Asks by changing its label, as an address is tedious to type again. */
@Composable
private fun RemoveButton(feed: SavedFeed, model: PlayerViewModel, focus: FocusMemory) {
    var asking by remember(feed) { mutableStateOf(false) }
    OutlinedButton(
        onClick = {
            if (asking) {
                focus.wanted = if (model.feeds.feeds.size > 1) ALL else "add"
                model.feeds.remove(feed)
            } else {
                asking = true
            }
        },
        modifier = Modifier
            .onFocusChanged { if (!it.hasFocus) asking = false }
            .remembersFocus(focus, "remove"),
    ) { Text(stringResource(if (asking) R.string.remove_confirm else R.string.remove)) }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun FeedChips(model: PlayerViewModel, focus: FocusMemory) {
    val library = model.feeds
    val selectedChip = remember { FocusRequester() }
    LazyRow(
        modifier = Modifier.fillMaxWidth().focusRestorer(selectedChip),
        contentPadding = PaddingValues(
            start = 12.dp,
            top = 10.dp,
            end = OverscanHorizontal,
            bottom = 4.dp,
        ),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        items(listOf(null) + library.feeds, key = { feedKey(it) }) { feed ->
            val isSelected = feed == library.selected
            FilterChip(
                selected = isSelected,
                onClick = { library.selected = feed },
                colors = FilterChipDefaults.colors(
                    selectedContainerColor = MaterialTheme.colorScheme.primaryContainer,
                    selectedContentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                ),
                modifier = Modifier
                    .then(if (isSelected) Modifier.focusRequester(selectedChip) else Modifier)
                    .remembersFocus(focus, feedKey(feed)),
            ) { Text(feed?.title ?: stringResource(R.string.all_feeds), maxLines = 1) }
        }
    }
}

@Composable
fun AddFeedScreen(model: PlayerViewModel) {
    val focus = rememberFocusMemory("address")
    val scope = rememberCoroutineScope()
    var address by rememberSaveable { mutableStateOf("") }
    var checking by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    val add = {
        if (!checking && address.isNotBlank()) {
            checking = true
            error = null
            scope.launch {
                error = model.feeds.add(address)
                checking = false
                if (error == null) model.back()
            }
        }
    }

    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(20.dp)) {
        QueryField(
            value = address,
            onValueChange = { address = it },
            hint = stringResource(R.string.feed_address),
            focus = focus,
            key = "address",
            onDown = { focus.wanted = "add" },
            onDone = add,
        )
        Button(
            onClick = add,
            modifier = Modifier
                .padding(start = OverscanHorizontal)
                .remembersFocus(focus, "add"),
        ) { Text(stringResource(R.string.add_feed)) }
        val message = when {
            checking -> stringResource(R.string.checking_feed)
            else -> error?.let { stringResource(R.string.add_feed_failed, it) }
                ?: stringResource(R.string.feed_address_hint)
        }
        Text(
            message,
            modifier = Modifier.padding(horizontal = OverscanHorizontal),
            style = MaterialTheme.typography.bodyLarge,
        )
    }
}
