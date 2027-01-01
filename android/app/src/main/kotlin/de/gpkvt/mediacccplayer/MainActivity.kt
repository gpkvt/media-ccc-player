package de.gpkvt.mediacccplayer

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.tv.material3.Button
import androidx.tv.material3.ListItem
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Surface
import androidx.tv.material3.Text
import androidx.tv.material3.darkColorScheme
import uniffi.player_android.ArchiveConference

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme(colorScheme = darkColorScheme()) {
                Surface(modifier = Modifier.fillMaxSize(), shape = RectangleShape) {
                    ArchiveScreen()
                }
            }
        }
    }
}

@Composable
private fun ArchiveScreen(viewModel: ArchiveViewModel = viewModel()) {
    // Keep content inside the area that TVs with overscan still show.
    Column(
        modifier = Modifier.padding(horizontal = 48.dp, vertical = 27.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            text = stringResource(R.string.archive_title),
            style = MaterialTheme.typography.headlineMedium,
        )
        when (val state = viewModel.state) {
            ArchiveState.Loading -> Text(stringResource(R.string.archive_loading))
            is ArchiveState.Failed -> LoadFailure(state.reason, viewModel::load)
            is ArchiveState.Loaded ->
                if (state.conferences.isEmpty()) {
                    Text(stringResource(R.string.archive_empty))
                } else {
                    ConferenceList(state.conferences)
                }
        }
    }
}

@Composable
private fun LoadFailure(reason: String, onRetry: () -> Unit) {
    val focus = remember { FocusRequester() }
    Text(stringResource(R.string.archive_failed, reason))
    Button(onClick = onRetry, modifier = Modifier.focusRequester(focus)) {
        Text(stringResource(R.string.retry))
    }
    LaunchedEffect(Unit) { focus.requestFocus() }
}

@Composable
private fun ConferenceList(conferences: List<ArchiveConference>) {
    val focus = remember { FocusRequester() }
    LazyColumn(
        contentPadding = PaddingValues(vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        itemsIndexed(conferences) { index, conference ->
            ListItem(
                selected = false,
                // Opening a conference is not implemented yet.
                onClick = {},
                headlineContent = { Text(conference.label) },
                modifier = if (index == 0) Modifier.focusRequester(focus) else Modifier,
            )
        }
    }
    // A remote has no pointer, so something must be focused from the start.
    LaunchedEffect(Unit) { focus.requestFocus() }
}
