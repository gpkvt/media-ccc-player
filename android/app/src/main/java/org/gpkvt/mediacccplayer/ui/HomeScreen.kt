package org.gpkvt.mediacccplayer.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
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
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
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
import org.gpkvt.mediacccplayer.core.Availability
import org.gpkvt.mediacccplayer.core.Congress
import org.gpkvt.mediacccplayer.core.Day

private fun congressKey(congress: Congress) = "congress:${congress.acronym}"

@Composable
fun HomeScreen(model: PlayerViewModel) {
    val focus = rememberFocusMemory()

    when (val congresses = model.congresses) {
        Load.Loading -> Message(stringResource(R.string.loading_archive))
        is Load.Failed -> {
            LaunchedEffect(congresses) { focus.wanted = "retry" }
            LoadError(congresses.reason, focus, onRetry = model::loadCongresses)
        }
        is Load.Ready -> if (congresses.value.isEmpty()) {
            Message(stringResource(R.string.archive_empty))
        } else {
            Row(Modifier.fillMaxSize()) {
                CongressList(congresses.value, model, focus)
                Box(Modifier.weight(1f).fillMaxHeight()) { Programme(model, focus) }
            }
        }
    }
}

@Composable
private fun CongressList(congresses: List<Congress>, model: PlayerViewModel, focus: FocusMemory) {
    // Something must have the focus while the first congress loads.
    LaunchedEffect(Unit) {
        if (focus.last == null && focus.wanted == null) focus.wanted = congressKey(congresses.first())
    }

    LazyColumn(
        modifier = Modifier
            .width(228.dp)
            .fillMaxHeight()
            .background(MaterialTheme.colorScheme.surfaceVariant),
        contentPadding = PaddingValues(
            start = OverscanHorizontal,
            top = OverscanVertical,
            end = 12.dp,
            bottom = OverscanVertical,
        ),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        items(congresses, key = { it.acronym }) { congress ->
            ListItem(
                selected = congress.acronym == model.selectedCongress?.acronym,
                onClick = { model.selectCongress(congress) },
                headlineContent = { Text(congress.acronym.uppercase(), maxLines = 1) },
                trailingContent = congress.year?.let { { Text(it.toString()) } },
                modifier = Modifier.remembersFocus(focus, congressKey(congress)),
            )
        }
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
    var inGrid by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val chipColors = FilterChipDefaults.colors(
        selectedContainerColor = MaterialTheme.colorScheme.primaryContainer,
        selectedContentColor = MaterialTheme.colorScheme.onPrimaryContainer,
    )

    // Move on to the talks, unless the user went elsewhere while they loaded.
    LaunchedEffect(loaded) {
        // The list may not even have received its first focus yet.
        val place = focus.wanted ?: focus.last
        if (place == null || place == congressKey(loaded.congress)) {
            focus.wanted = talks.firstOrNull()?.let(::talkKey)
        }
    }

    // Back returns from deep inside a day to the day selection, then leaves.
    BackHandler(enabled = inGrid) {
        scope.launch {
            grid.scrollToItem(0)
            focus.wanted = "day:$dayIndex"
        }
    }

    Column(Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, top = OverscanVertical, end = OverscanHorizontal),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    loaded.title,
                    style = MaterialTheme.typography.headlineSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                val notice = when {
                    loaded.recordingsOnly -> R.string.recordings_only
                    loaded.recordingsUnavailable -> R.string.recordings_unavailable
                    else -> null
                }
                if (notice != null) {
                    Text(
                        stringResource(notice),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            Button(
                onClick = { model.open(Screen.Search) },
                modifier = Modifier.remembersFocus(focus, "search"),
            ) { Text(stringResource(R.string.search)) }
        }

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
            TalkGrid(
                talks = talks,
                history = model.history,
                focus = focus,
                onOpen = { model.open(Screen.Details(it.id)) },
                modifier = Modifier.fillMaxSize().onFocusChanged { inGrid = it.hasFocus },
                state = grid,
            )
        }
    }
}

@Composable
private fun dayLabel(day: Day): String {
    val date = day.date?.let(::formatDay) ?: return stringResource(R.string.unscheduled)
    return day.number?.let { stringResource(R.string.day_number, it.toInt(), date) } ?: date
}
