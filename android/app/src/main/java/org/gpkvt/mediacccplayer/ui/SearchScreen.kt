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
import org.gpkvt.mediacccplayer.LoadedCongress
import org.gpkvt.mediacccplayer.PlayerViewModel
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.Screen
import org.gpkvt.mediacccplayer.core.Talk

@Composable
fun SearchScreen(loaded: LoadedCongress, model: PlayerViewModel) {
    val focus = rememberFocusMemory("query")
    var query by rememberSaveable { mutableStateOf("") }
    var results by remember { mutableStateOf<List<Talk>?>(null) }
    var fieldFocused by remember { mutableStateOf(false) }

    LaunchedEffect(query) {
        if (query.isBlank()) {
            results = null
            return@LaunchedEffect
        }
        if (results != null) delay(200)
        results = withContext(Dispatchers.Default) { loaded.programme.search(query) }
    }

    val goToResults: () -> Unit = {
        results?.firstOrNull()?.let { focus.wanted = talkKey(it) }
    }

    Column(Modifier.fillMaxSize()) {
        val shape = RoundedCornerShape(8.dp)
        BasicTextField(
            value = query,
            onValueChange = { query = it },
            modifier = Modifier
                .padding(start = OverscanHorizontal, top = OverscanVertical, end = OverscanHorizontal)
                .fillMaxWidth()
                // The field would otherwise keep the focus and only move its cursor.
                .onPreviewKeyEvent {
                    if (it.key != Key.DirectionDown) return@onPreviewKeyEvent false
                    if (it.type == KeyEventType.KeyDown) goToResults()
                    true
                }
                .onFocusChanged { fieldFocused = it.isFocused }
                .remembersFocus(focus, "query")
                .testTag("query"),
            singleLine = true,
            textStyle = MaterialTheme.typography.titleLarge
                .copy(color = MaterialTheme.colorScheme.onSurface),
            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(
                onSearch = {
                    defaultKeyboardAction(ImeAction.Done)
                    goToResults()
                },
            ),
            decorationBox = { field ->
                Box(
                    Modifier
                        .background(MaterialTheme.colorScheme.surfaceVariant, shape)
                        .border(
                            2.dp,
                            if (fieldFocused) MaterialTheme.colorScheme.primary else Color.Transparent,
                            shape,
                        )
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                ) {
                    if (query.isEmpty()) {
                        Text(
                            stringResource(R.string.search_hint, loaded.title),
                            style = MaterialTheme.typography.titleLarge,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    field()
                }
            },
        )

        val talks = results
        when {
            talks == null -> Unit
            talks.isEmpty() -> Message(stringResource(R.string.search_empty))
            else -> TalkGrid(
                talks = talks,
                history = model.history,
                focus = focus,
                onOpen = { model.open(Screen.Details(it.id)) },
                modifier = Modifier
                    .fillMaxSize()
                    .padding(start = OverscanHorizontal - 12.dp),
                columns = 4,
            )
        }
    }
}
