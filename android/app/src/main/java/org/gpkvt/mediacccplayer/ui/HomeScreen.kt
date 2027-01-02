package org.gpkvt.mediacccplayer.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Button
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.FilterChip
import androidx.tv.material3.FilterChipDefaults
import androidx.tv.material3.ListItem
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import kotlinx.coroutines.launch
import org.gpkvt.mediacccplayer.Load
import org.gpkvt.mediacccplayer.LoadedCongress
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.Screen
import org.gpkvt.mediacccplayer.Source
import org.gpkvt.mediacccplayer.core.Availability
import org.gpkvt.mediacccplayer.core.Congress
import org.gpkvt.mediacccplayer.core.Day

const val GRONKH = "gronkh"
const val FEEDS = "feeds"

private fun congressKey(congress: Congress) = "congress:${congress.acronym}"

@Composable
fun HomeScreen(model: PlayerViewModel) {
    val focus = rememberFocusMemory(GRONKH)

    Row(Modifier.fillMaxSize()) {
        Sources(model, focus)
        Box(Modifier.weight(1f).fillMaxHeight()) {
            when {
                model.source == Source.GRONKH -> Streams(model, focus)
                model.source == Source.FEEDS -> Feeds(model, focus)
                else -> Congresses(model, focus)
            }
        }
    }
}

@Composable
private fun Congresses(model: PlayerViewModel, focus: FocusMemory) {
    when (val congresses = model.congresses) {
        Load.Loading -> Message(stringResource(R.string.loading_archive))
        is Load.Failed -> {
            LaunchedEffect(congresses) { focus.wanted = "retry" }
            LoadError(congresses.reason, focus, onRetry = model::loadCongresses)
        }
        is Load.Ready -> if (congresses.value.isEmpty()) {
            Message(stringResource(R.string.archive_empty))
        } else {
            // Waiting on the congress that loads, and not on the topmost source, tells
            // the arrival of its talks from a move that the user made meanwhile.
            LaunchedEffect(Unit) {
                val place = focus.wanted ?: focus.last
                if (place == null || place == GRONKH) {
                    focus.wanted = model.selectedCongress?.let(::congressKey)
                }
            }
            Programme(model, focus)
        }
    }
}

@Composable
private fun Sources(model: PlayerViewModel, focus: FocusMemory) {
    val congresses = (model.congresses as? Load.Ready)?.value.orEmpty()
    val selectedKey = when (model.source) {
        Source.GRONKH -> GRONKH
        Source.FEEDS -> FEEDS
        Source.CONGRESS -> model.selectedCongress?.let(::congressKey)
    }
    val selected = remember { FocusRequester() }
    val list = rememberLazyListState()
    fun Modifier.marked(key: String) = if (key == selectedKey) focusRequester(selected) else this

    LazyColumn(
        modifier = Modifier
            .width(228.dp)
            .fillMaxHeight()
            .focusProperties {
                // Left leads to the selected source instead of the nearest one.
                onEnter = {
                    if (requestedFocusDirection == FocusDirection.Left &&
                        list.layoutInfo.visibleItemsInfo.any { it.key == selectedKey }
                    ) {
                        selected.requestFocus()
                    }
                }
            }
            .focusGroup()
            .background(MaterialTheme.colorScheme.surfaceVariant),
        state = list,
        contentPadding = PaddingValues(
            start = OverscanHorizontal,
            top = OverscanVertical,
            end = 12.dp,
            bottom = OverscanVertical,
        ),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        item(key = GRONKH) {
            ListItem(
                selected = model.source == Source.GRONKH,
                onClick = model::selectGronkh,
                headlineContent = { Text(stringResource(R.string.gronkh), maxLines = 1) },
                modifier = Modifier.marked(GRONKH).remembersFocus(focus, GRONKH),
            )
        }
        item(key = FEEDS) {
            ListItem(
                selected = model.source == Source.FEEDS,
                onClick = model::selectFeeds,
                headlineContent = { Text(stringResource(R.string.feeds), maxLines = 1) },
                modifier = Modifier.marked(FEEDS).remembersFocus(focus, FEEDS),
            )
        }
        // Sorted by year, so that a group keeps its place.
        congresses.groupBy { it.year }.forEach { (year, group) ->
            item(key = "year:$year") {
                Text(
                    year?.toString() ?: stringResource(R.string.other_years),
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier
                        .padding(start = 16.dp, top = 12.dp)
                        .semantics { heading() },
                )
            }
            items(group, key = { congressKey(it) }) { congress ->
                ListItem(
                    selected = model.source == Source.CONGRESS &&
                        congress.acronym == model.selectedCongress?.acronym,
                    onClick = { model.selectCongress(congress) },
                    headlineContent = { Text(congress.acronym.uppercase(), maxLines = 1) },
                    modifier = Modifier
                        .marked(congressKey(congress))
                        .remembersFocus(focus, congressKey(congress)),
                )
            }
        }
    }
}

@Composable
private fun Streams(model: PlayerViewModel, focus: FocusMemory) {
    val archive = model.streams
    val grid = rememberLazyGridState()
    val first = archive.streams.firstOrNull()
    val error = archive.error

    LaunchedEffect(first != null) {
        val place = focus.wanted ?: focus.last
        if (first != null && (place == null || place == GRONKH)) focus.wanted = streamKey(first)
    }
    // Loads the next page before the user reaches the end.
    LaunchedEffect(grid) {
        snapshotFlow {
            val last = grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
            archive.streams.isNotEmpty() && last >= archive.streams.size - 9
        }.collect { if (it) archive.loadMore() }
    }

    if (first == null) {
        if (error == null) {
            Message(stringResource(R.string.loading_congress, stringResource(R.string.gronkh)))
        } else {
            LaunchedEffect(error) { focus.wanted = "retry" }
            LoadError(
                reason = error,
                focus = focus,
                onRetry = {
                    focus.wanted = GRONKH
                    archive.loadMore()
                },
            )
        }
        return
    }

    BackToTop(grid, focus, target = "search") { gridModifier ->
        Column(Modifier.fillMaxSize()) {
            TitleBar(stringResource(R.string.gronkh), notice = error, model, focus)
            CardGrid(
                cards = archive.streams.map { streamCard(it, model) },
                focus = focus,
                modifier = gridModifier.fillMaxSize(),
                state = grid,
            )
        }
    }
}

/** Lets Back return from deep inside a grid to [target] above it, then leave. */
@Composable
fun BackToTop(
    grid: LazyGridState,
    focus: FocusMemory,
    target: String,
    content: @Composable (gridModifier: Modifier) -> Unit,
) {
    var inGrid by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    BackHandler(enabled = inGrid) {
        scope.launch {
            grid.scrollToItem(0)
            focus.wanted = target
        }
    }
    content(Modifier.onFocusChanged { inGrid = it.hasFocus })
}

@Composable
fun TitleBar(
    title: String,
    notice: String?,
    model: PlayerViewModel,
    focus: FocusMemory,
    actions: @Composable () -> Unit = {},
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 12.dp, top = OverscanVertical, end = OverscanHorizontal),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                title,
                style = MaterialTheme.typography.headlineSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (notice != null) {
                Text(
                    notice,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        actions()
        Button(
            onClick = { model.open(Screen.Search) },
            modifier = Modifier.remembersFocus(focus, "search"),
        ) { Text(stringResource(R.string.search)) }
    }
}

@Composable
private fun Programme(model: PlayerViewModel, focus: FocusMemory) {
    val congress = model.selectedCongress ?: return

    when (val loaded = model.loaded) {
        Load.Loading -> Message(stringResource(R.string.loading_congress, congress.title))
        is Load.Failed -> LoadError(
            reason = loaded.reason,
            focus = focus,
            onRetry = {
                // The button disappears, so its focus has to go somewhere.
                focus.wanted = congressKey(congress)
                model.selectCongress(congress)
            },
        )
        is Load.Ready -> key(loaded.value) { Days(loaded.value, model, focus) }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun Days(loaded: LoadedCongress, model: PlayerViewModel, focus: FocusMemory) {
    var dayIndex by rememberSaveable(loaded.congress.acronym) { mutableIntStateOf(0) }
    val onlyRecorded = model.onlyRecorded
    val day = loaded.days.getOrNull(dayIndex)
    val talks = remember(day, onlyRecorded) {
        day?.talks.orEmpty().filter { !onlyRecorded || it.availability == Availability.RELEASED }
    }
    val grid = key(dayIndex, onlyRecorded) { rememberLazyGridState() }
    val chipColors = FilterChipDefaults.colors(
        selectedContainerColor = MaterialTheme.colorScheme.primaryContainer,
        selectedContentColor = MaterialTheme.colorScheme.onPrimaryContainer,
    )

    // Move on to the talks, unless the user went elsewhere while they loaded.
    LaunchedEffect(loaded) {
        val place = focus.wanted ?: focus.last
        if (place == null || place == congressKey(loaded.congress)) {
            focus.wanted = talks.firstOrNull()?.let(::talkKey)
        }
    }

    val notice = when {
        loaded.recordingsOnly -> stringResource(R.string.recordings_only)
        loaded.recordingsUnavailable -> stringResource(R.string.recordings_unavailable)
        else -> null
    }

    BackToTop(grid, focus, target = "day:$dayIndex") { gridModifier ->
        Column(Modifier.fillMaxSize()) {
            TitleBar(loaded.title, notice, model, focus)

            val selectedDay = remember { FocusRequester() }
            LazyRow(
                modifier = Modifier.fillMaxWidth().focusRestorer(selectedDay),
                contentPadding = PaddingValues(
                    start = 12.dp,
                    top = 10.dp,
                    end = OverscanHorizontal,
                    bottom = 4.dp,
                ),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                itemsIndexed(loaded.days) { index, item ->
                    FilterChip(
                        selected = index == dayIndex,
                        onClick = { dayIndex = index },
                        colors = chipColors,
                        modifier = Modifier
                            .then(if (index == dayIndex) Modifier.focusRequester(selectedDay) else Modifier)
                            .remembersFocus(focus, "day:$index"),
                    ) { Text(dayLabel(item)) }
                }
                item {
                    FilterChip(
                        selected = onlyRecorded,
                        onClick = model::toggleOnlyRecorded,
                        colors = chipColors,
                        modifier = Modifier.padding(start = 16.dp).remembersFocus(focus, "recorded"),
                    ) { Text(stringResource(R.string.only_recorded)) }
                }
            }

            if (talks.isEmpty()) {
                Message(stringResource(R.string.nothing_recorded))
            } else {
                CardGrid(
                    cards = talks.map { talkCard(it, loaded, model) },
                    focus = focus,
                    modifier = gridModifier.fillMaxSize(),
                    state = grid,
                )
            }
        }
    }
}

@Composable
private fun dayLabel(day: Day): String {
    val date = day.date?.let(::formatDay) ?: return stringResource(R.string.unscheduled)
    return day.number?.let { stringResource(R.string.day_number, it.toInt(), date) } ?: date
}
