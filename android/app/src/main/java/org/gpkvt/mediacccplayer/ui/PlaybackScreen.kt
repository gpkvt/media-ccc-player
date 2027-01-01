package org.gpkvt.mediacccplayer.ui

import androidx.activity.compose.BackHandler
import androidx.annotation.OptIn
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.ui.PlayerView
import androidx.tv.material3.ListItem
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import kotlinx.coroutines.delay
import org.gpkvt.mediacccplayer.R
import org.gpkvt.mediacccplayer.Screen
import org.gpkvt.mediacccplayer.WatchHistory
import org.gpkvt.mediacccplayer.core.Chapter

private const val OVERLAY_MS = 4_000L
private const val SEEK_DELAY_MS = 500L
private const val SAVE_INTERVAL_MS = 5_000L
private val SPEEDS = listOf(0.75f, 1f, 1.25f, 1.5f, 1.75f, 2f)

/** Plays a talk. Everything works with the arrows, OK and Back. */
@OptIn(UnstableApi::class)
@Composable
fun PlaybackScreen(playback: Screen.Playback, history: WatchHistory, onClose: () -> Unit) {
    val context = LocalContext.current
    var version by rememberSaveable { mutableIntStateOf(playback.version) }
    var startMs by rememberSaveable { mutableLongStateOf(playback.startMs) }
    var returning by rememberSaveable { mutableStateOf(false) }
    var player by remember { mutableStateOf<ExoPlayer?>(null) }

    // Decoders are scarce on TVs, so the player exists only while it is visible.
    LifecycleStartEffect(Unit) {
        val created = ExoPlayer.Builder(context)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(C.USAGE_MEDIA)
                    .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
                    .build(),
                true,
            )
            .setHandleAudioBecomingNoisy(true)
            .build()
        val session = MediaSession.Builder(context, created).build()
        created.setMediaItem(mediaItem(playback, version), startMs)
        created.playWhenReady = !returning
        created.prepare()
        player = created

        onStopOrDispose {
            created.saveTo(history, playback.guid)
            startMs = created.currentPosition
            returning = true
            player = null
            session.release()
            created.release()
        }
    }

    player?.let { current ->
        PlayerControls(
            player = current,
            playback = playback,
            version = version,
            history = history,
            onVersion = {
                version = it
                current.setMediaItem(mediaItem(playback, it), current.currentPosition)
                current.prepare()
                current.play()
            },
            onClose = onClose,
        )
    }
}

private fun mediaItem(playback: Screen.Playback, version: Int): MediaItem {
    val recording = playback.recordings[version]
    return MediaItem.Builder()
        .setUri(recording.url)
        // The address of a playlist does not always reveal its type.
        .setMimeType(recording.mimeType.takeIf { it == HLS })
        .setMediaMetadata(MediaMetadata.Builder().setTitle(playback.title).build())
        .build()
}

private fun Player.saveTo(history: WatchHistory, guid: String) {
    // Without a duration nothing was played yet, and the old progress stays valid.
    if (duration != C.TIME_UNSET) history.save(guid, currentPosition, duration)
}

@OptIn(UnstableApi::class)
@Composable
private fun PlayerControls(
    player: ExoPlayer,
    playback: Screen.Playback,
    version: Int,
    history: WatchHistory,
    onVersion: (Int) -> Unit,
    onClose: () -> Unit,
) {
    var playing by remember { mutableStateOf(player.playWhenReady) }
    var error by remember { mutableStateOf<PlaybackException?>(null) }
    var tracks by remember { mutableStateOf(player.currentTracks) }
    var speed by remember { mutableFloatStateOf(player.playbackParameters.speed) }
    var position by remember { mutableLongStateOf(player.currentPosition) }
    var seekTarget by remember { mutableStateOf<Long?>(null) }
    var options by remember { mutableStateOf(false) }
    var overlay by remember { mutableStateOf(true) }
    // Counts key presses, so that each one restarts the overlay's timer.
    var activity by remember { mutableIntStateOf(0) }
    val root = remember { FocusRequester() }

    DisposableEffect(player) {
        val listener = object : Player.Listener {
            override fun onEvents(source: Player, events: Player.Events) {
                playing = source.playWhenReady
                error = source.playerError
                tracks = source.currentTracks
                speed = source.playbackParameters.speed
                if (source.playbackState == Player.STATE_ENDED) {
                    source.saveTo(history, playback.guid)
                    onClose()
                }
            }
        }
        player.addListener(listener)
        onDispose { player.removeListener(listener) }
    }

    LaunchedEffect(player) {
        while (true) {
            position = player.currentPosition
            delay(500)
        }
    }
    LaunchedEffect(player, playing) {
        while (playing) {
            delay(SAVE_INTERVAL_MS)
            player.saveTo(history, playback.guid)
        }
    }

    // Seeks once after the last press instead of reloading for every step.
    LaunchedEffect(seekTarget) {
        seekTarget?.let {
            delay(SEEK_DELAY_MS)
            player.seekTo(it)
            position = it
            seekTarget = null
        }
    }
    LaunchedEffect(overlay, activity, playing, error) {
        if (overlay && playing && error == null) {
            delay(OVERLAY_MS)
            overlay = false
        }
    }
    LaunchedEffect(options) { if (!options) root.requestFocus() }

    val view = LocalView.current
    DisposableEffect(playing) {
        view.keepScreenOn = playing
        onDispose { view.keepScreenOn = false }
    }

    BackHandler(enabled = options || (overlay && playing && error == null)) {
        if (options) options = false else overlay = false
    }

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black)
            .focusRequester(root)
            .onKeyEvent { event ->
                // Compose would only move the focus from the options to the player.
                if (options && event.key == Key.Back) {
                    if (event.type == KeyEventType.KeyDown) options = false
                    return@onKeyEvent true
                }
                val command = remoteCommand(event.nativeKeyEvent)
                    ?: return@onKeyEvent false
                // The arrows and OK belong to the open options.
                if (options && !command.mediaKey) return@onKeyEvent false
                activity++
                overlay = true
                when (val action = command.action) {
                    is RemoteAction.Seek -> if (player.duration != C.TIME_UNSET) {
                        seekTarget = ((seekTarget ?: player.currentPosition) + action.byMs)
                            .coerceIn(0, player.duration)
                    }
                    is RemoteAction.Chapter -> chapterTarget(
                        chapterStarts = playback.chapters.map { it.startMs },
                        positionMs = seekTarget ?: player.currentPosition,
                        forward = action.forward,
                    )?.let { seekTarget = it }
                    RemoteAction.Toggle -> when {
                        error != null -> player.prepare()
                        player.playWhenReady -> player.pause()
                        else -> player.play()
                    }
                    RemoteAction.Play -> player.play()
                    RemoteAction.Pause -> player.pause()
                    RemoteAction.Stop -> onClose()
                    RemoteAction.Options -> options = !options
                    RemoteAction.ShowProgress -> Unit
                }
                true
            }
            .focusable()
            .testTag("player"),
    ) {
        AndroidView(
            factory = {
                PlayerView(it).apply {
                    useController = false
                    isFocusable = false
                    setShowBuffering(PlayerView.SHOW_BUFFERING_WHEN_PLAYING)
                    this.player = player
                }
            },
            modifier = Modifier.fillMaxSize(),
            onRelease = { it.player = null },
        )

        // An error stays visible, even if it comes after the progress was hidden.
        if ((overlay || error != null) && !options) {
            ProgressOverlay(
                title = playback.title,
                chapter = playback.chapters
                    .takeIf { it.size > 1 }
                    ?.lastOrNull { it.startMs <= (seekTarget ?: position) }
                    ?.title,
                positionMs = seekTarget ?: position,
                durationMs = player.duration.takeIf { it != C.TIME_UNSET } ?: 0,
                paused = !playing,
                error = error,
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
        if (options) {
            OptionsPanel(
                chapters = playback.chapters.takeIf { it.size > 1 }.orEmpty(),
                positionMs = position,
                onChapter = {
                    player.seekTo(it.startMs)
                    position = it.startMs
                    options = false
                },
                audio = audioChoices(tracks),
                speed = speed,
                versions = playback.recordings.map { it.label(stringResource(R.string.audio_only)) },
                version = version,
                onAudio = { group, track ->
                    player.trackSelectionParameters = player.trackSelectionParameters
                        .buildUpon()
                        .setOverrideForType(TrackSelectionOverride(group.mediaTrackGroup, track))
                        .build()
                    options = false
                },
                onSpeed = {
                    player.setPlaybackSpeed(it)
                    options = false
                },
                onVersion = {
                    if (it != version || error != null) onVersion(it)
                    options = false
                },
                modifier = Modifier.align(Alignment.CenterEnd),
            )
        }
    }
}

@Composable
private fun ProgressOverlay(
    title: String,
    chapter: String?,
    positionMs: Long,
    durationMs: Long,
    paused: Boolean,
    error: PlaybackException?,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier
            .fillMaxWidth()
            .background(Brush.verticalGradient(listOf(Color.Transparent, Color(0xE6000000))))
            .padding(horizontal = OverscanHorizontal)
            .padding(top = 64.dp, bottom = OverscanVertical),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (error != null) {
            Text(
                stringResource(R.string.playback_failed, error.errorCodeName),
                style = MaterialTheme.typography.titleLarge,
            )
            Text(stringResource(R.string.playback_failed_hint))
            return@Column
        }
        Text(title, style = MaterialTheme.typography.titleLarge, maxLines = 1)
        ProgressLine(if (durationMs > 0) positionMs.toFloat() / durationMs else 0f)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(
                listOfNotNull(
                    "${formatTime(positionMs)} / ${formatTime(durationMs)}",
                    chapter,
                    if (paused) stringResource(R.string.player_paused) else null,
                ).joinToString("  ·  "),
                modifier = Modifier.testTag("position"),
            )
            Text(
                stringResource(R.string.player_hint),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

private class AudioChoice(
    val group: Tracks.Group,
    val track: Int,
    val language: String?,
    val selected: Boolean,
)

@OptIn(UnstableApi::class)
private fun audioChoices(tracks: Tracks): List<AudioChoice> = tracks.groups
    .filter { it.type == C.TRACK_TYPE_AUDIO }
    .flatMap { group ->
        (0 until group.length).filter(group::isTrackSupported).map { track ->
            val format = group.getTrackFormat(track)
            AudioChoice(
                group = group,
                track = track,
                language = format.language?.takeIf { it != C.LANGUAGE_UNDETERMINED },
                selected = group.isTrackSelected(track),
            )
        }
    }

@Composable
private fun OptionsPanel(
    chapters: List<Chapter>,
    positionMs: Long,
    onChapter: (Chapter) -> Unit,
    audio: List<AudioChoice>,
    speed: Float,
    versions: List<String>,
    version: Int,
    onAudio: (Tracks.Group, Int) -> Unit,
    onSpeed: (Float) -> Unit,
    onVersion: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val showAudio = audio.size > 1
    val chapter = remember { chapters.indexOfLast { it.startMs <= positionMs }.coerceAtLeast(0) }
    val focus = rememberFocusMemory(
        when {
            chapters.isNotEmpty() -> "chapter:$chapter"
            showAudio -> "audio:${audio.indexOfFirst { it.selected }.coerceAtLeast(0)}"
            else -> "speed:${SPEEDS.indexOf(speed).coerceAtLeast(0)}"
        },
    )
    // The focused chapter must be in view to receive the focus.
    val list = rememberLazyListState(initialFirstVisibleItemIndex = chapter)
    LazyColumn(
        modifier = modifier
            .width(400.dp)
            .fillMaxHeight()
            .background(Color(0xF20E1116))
            .testTag("options"),
        state = list,
        contentPadding = PaddingValues(
            start = 16.dp,
            top = OverscanVertical,
            end = OverscanHorizontal,
            bottom = OverscanVertical,
        ),
    ) {
        if (chapters.isNotEmpty()) {
            item { OptionHeading(stringResource(R.string.chapters)) }
            itemsIndexed(chapters) { index, item ->
                Option(
                    text = "${formatTime(item.startMs)}  ${item.title}",
                    selected = index == chapter,
                    onClick = { onChapter(item) },
                    modifier = Modifier.remembersFocus(focus, "chapter:$index"),
                )
            }
        }
        if (showAudio) {
            item { OptionHeading(stringResource(R.string.audio_track)) }
            itemsIndexed(audio) { index, choice ->
                Option(
                    text = choice.language?.let(::languageName)
                        ?: stringResource(R.string.audio_track_number, index + 1),
                    selected = choice.selected,
                    onClick = { onAudio(choice.group, choice.track) },
                    modifier = Modifier.remembersFocus(focus, "audio:$index"),
                )
            }
        }
        item { OptionHeading(stringResource(R.string.speed)) }
        itemsIndexed(SPEEDS) { index, value ->
            Option(
                text = "$value×",
                selected = value == speed,
                onClick = { onSpeed(value) },
                modifier = Modifier.remembersFocus(focus, "speed:$index"),
            )
        }
        if (versions.size > 1) {
            item { OptionHeading(stringResource(R.string.recording_version)) }
            itemsIndexed(versions) { index, label ->
                Option(
                    text = label,
                    selected = index == version,
                    onClick = { onVersion(index) },
                    modifier = Modifier.remembersFocus(focus, "version:$index"),
                )
            }
        }
    }
}

@Composable
private fun OptionHeading(text: String) {
    Text(
        text,
        modifier = Modifier.padding(start = 16.dp, top = 16.dp, bottom = 4.dp),
        style = MaterialTheme.typography.titleSmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun Option(
    text: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ListItem(
        selected = selected,
        onClick = onClick,
        headlineContent = { Text(text) },
        modifier = modifier,
    )
}
