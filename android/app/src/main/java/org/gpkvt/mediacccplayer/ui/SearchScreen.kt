package org.gpkvt.mediacccplayer.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.gpkvt.mediacccplayer.Load
import org.gpkvt.mediacccplayer.LoadedCongress
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R

/** Nobody steps through more with a remote. */
private const val MAX_RESULTS = 200

@Composable
fun TalkSearch(loaded: LoadedCongress, model: PlayerViewModel) {
    SearchScreen(stringResource(R.string.search_hint, loaded.title)) { query ->
        val talks = withContext(Dispatchers.Default) { loaded.programme.search(query) }
        Load.Ready(talks.map { talkCard(it, loaded, model) })
    }
}

@Composable
fun StreamSearch(model: PlayerViewModel) {
    SearchScreen(stringResource(R.string.search_streams_hint)) { query ->
        when (val streams = model.searchStreams(query)) {
            Load.Loading -> Load.Loading
            is Load.Failed -> streams
            is Load.Ready -> Load.Ready(streams.value.map { streamCard(it, model) })
        }
    }
}

@Composable
fun FeedSearch(model: PlayerViewModel) {
    SearchScreen(stringResource(R.string.search_feeds_hint)) { query ->
        val videos = withContext(Dispatchers.Default) {
            model.feeds.search(query).take(MAX_RESULTS)
        }
        Load.Ready(videos.map { feedVideoCard(it, model) })
    }
}

@Composable
private fun SearchScreen(hint: String, search: suspend (String) -> Load<List<CardItem>>) {
    val focus = rememberFocusMemory("query")
    var query by rememberSaveable { mutableStateOf("") }
    var results by remember { mutableStateOf<Load<List<CardItem>>?>(null) }
    var searched by rememberSaveable { mutableStateOf("") }

    LaunchedEffect(query) {
        if (query.isBlank()) {
            results = null
            return@LaunchedEffect
        }
        // Waits for a pause in typing. Coming back shows the results at once.
        if (query != searched) delay(400)
        results = search(query)
        searched = query
    }

    val goToResults: () -> Unit = {
        (results as? Load.Ready)?.value?.firstOrNull()?.let { focus.wanted = it.key }
    }

    Column(Modifier.fillMaxSize()) {
        QueryField(
            value = query,
            onValueChange = { query = it },
            hint = hint,
            focus = focus,
            key = "query",
            onDown = goToResults,
            onDone = goToResults,
        )

        when (val current = results) {
            null, Load.Loading -> Unit
            is Load.Failed -> Message(stringResource(R.string.load_failed, current.reason))
            is Load.Ready -> if (current.value.isEmpty()) {
                Message(stringResource(R.string.search_empty))
            } else {
                CardGrid(
                    cards = current.value,
                    focus = focus,
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(start = OverscanHorizontal - 12.dp),
                    columns = 4,
                )
            }
        }
    }
}

/** A line of text at the top of a screen. [key] is also its test tag. */
@Composable
fun QueryField(
    value: String,
    onValueChange: (String) -> Unit,
    hint: String,
    focus: FocusMemory,
    key: String,
    onDown: () -> Unit,
    onDone: () -> Unit,
) {
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(8.dp)
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = Modifier
            .padding(start = OverscanHorizontal, top = OverscanVertical, end = OverscanHorizontal)
            .fillMaxWidth()
            // The field would otherwise keep the focus and only move its cursor.
            .onPreviewKeyEvent {
                if (it.key != Key.DirectionDown) return@onPreviewKeyEvent false
                if (it.type == KeyEventType.KeyDown) onDown()
                true
            }
            .onFocusChanged { focused = it.isFocused }
            .remembersFocus(focus, key)
            .testTag(key),
        singleLine = true,
        textStyle = MaterialTheme.typography.titleLarge
            .copy(color = MaterialTheme.colorScheme.onSurface),
        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(
            onSearch = {
                defaultKeyboardAction(ImeAction.Done)
                onDone()
            },
        ),
        decorationBox = { field ->
            Box(
                Modifier
                    .background(MaterialTheme.colorScheme.surfaceVariant, shape)
                    .border(
                        2.dp,
                        if (focused) MaterialTheme.colorScheme.primary else Color.Transparent,
                        shape,
                    )
                    .padding(horizontal = 16.dp, vertical = 12.dp),
            ) {
                if (value.isEmpty()) {
                    Text(
                        hint,
                        style = MaterialTheme.typography.titleLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                field()
            }
        },
    )
}
