package org.gpkvt.mediacccplayer

import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.gpkvt.mediacccplayer.core.Feed
import org.gpkvt.mediacccplayer.core.FeedVideo
import org.json.JSONArray
import org.json.JSONObject

data class SavedFeed(val url: String, val title: String)

/** A video and the feed that it belongs to. */
data class FeedEntry(val feed: SavedFeed, val video: FeedVideo) {
    /** Different feeds can use the same IDs. Also identifies the video in the history. */
    val key: String get() = "${feed.url}#${video.id}"
}

/** The feeds that were added, on this device only, and their videos. */
class FeedLibrary(
    private val scope: CoroutineScope,
    private val backend: Backend,
    private val preferences: SharedPreferences,
) {
    private val saved = mutableStateListOf<SavedFeed>()
    private val loads = mutableStateMapOf<String, Load<Feed>>()

    val feeds: List<SavedFeed> get() = saved

    /** The feed whose videos are listed, or null for all feeds. */
    var selected: SavedFeed? by mutableStateOf(null)

    /** A feed that was just added. The list moves to its videos and resets this. */
    var added: Boolean by mutableStateOf(false)

    val loading: Boolean get() = shown.any { loads[it.url] == Load.Loading }

    /** The errors of the listed feeds, by title. */
    val errors: List<Pair<String, String>>
        get() = shown.mapNotNull { feed ->
            (loads[feed.url] as? Load.Failed)?.let { feed.title to it.reason }
        }

    private val shown: List<SavedFeed> get() = selected?.let(::listOf) ?: saved

    init {
        val stored = JSONArray(preferences.getString(FEEDS, null) ?: "[]")
        for (index in 0 until stored.length()) {
            val feed = stored.getJSONObject(index)
            saved += SavedFeed(feed.getString("url"), feed.getString("title"))
        }
    }

    /** The videos of the listed feeds, newest first. */
    fun entries(): List<FeedEntry> = entries(shown)

    fun search(query: String): List<FeedEntry> = entries(saved).filter {
        it.video.title.contains(query, ignoreCase = true) ||
            it.video.description.orEmpty().contains(query, ignoreCase = true)
    }

    private fun entries(feeds: List<SavedFeed>): List<FeedEntry> = feeds
        .flatMap { feed ->
            (loads[feed.url] as? Load.Ready)?.value?.videos.orEmpty().map { FeedEntry(feed, it) }
        }
        .sortedByDescending { it.video.published ?: Long.MIN_VALUE }

    /** Loads the feeds that have no videos yet. */
    fun load() = saved.filter { loads[it.url] !is Load.Ready }.forEach(::load)

    /** Loads all feeds again, and keeps the videos of those that fail. */
    fun reload() = saved.forEach(::load)

    private fun load(feed: SavedFeed) {
        if (loads[feed.url] == Load.Loading) return
        val old = loads[feed.url] as? Load.Ready
        if (old == null) loads[feed.url] = Load.Loading
        scope.launch {
            val result = fetch(feed.url)
            if (feed in saved) loads[feed.url] = if (result is Load.Failed && old != null) old else result
        }
    }

    /** Adds a feed if it has videos. Returns why it could not be added. */
    suspend fun add(address: String): String? = when (val result = fetch(address)) {
        Load.Loading -> null
        is Load.Failed -> result.reason
        is Load.Ready -> {
            val loaded = result.value
            val feed = saved.find { it.url == loaded.url }
                ?: SavedFeed(loaded.url, loaded.title).also {
                    saved += it
                    store()
                }
            loads[feed.url] = result
            selected = feed
            added = true
            null
        }
    }

    fun remove(feed: SavedFeed) {
        saved -= feed
        loads -= feed.url
        if (selected == feed) selected = null
        store()
    }

    private fun store() {
        val feeds = saved.map { JSONObject().put("url", it.url).put("title", it.title) }
        preferences.edit { putString(FEEDS, JSONArray(feeds).toString()) }
    }

    private suspend fun fetch(address: String): Load<Feed> = try {
        Load.Ready(withContext(Dispatchers.IO) { backend.feed(address) })
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (error: Exception) {
        Load.Failed(error.message ?: error.toString())
    }

    private companion object {
        const val FEEDS = "feeds"
    }
}
