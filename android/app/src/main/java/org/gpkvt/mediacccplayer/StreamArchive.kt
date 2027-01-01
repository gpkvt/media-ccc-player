package org.gpkvt.mediacccplayer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.gpkvt.mediacccplayer.core.Stream

/** The gronkh.tv archive, loaded page by page while the user scrolls. */
class StreamArchive(private val scope: CoroutineScope, private val backend: Backend) {
    private val loaded = mutableStateListOf<Stream>()
    private var nextPage = 1
    private var hasMore = true

    val streams: List<Stream> get() = loaded
    var loading: Boolean by mutableStateOf(false)
        private set
    var error: String? by mutableStateOf(null)
        private set

    fun loadMore() {
        if (loading || !hasMore) return
        loading = true
        error = null
        scope.launch {
            try {
                val page = withContext(Dispatchers.IO) { backend.streams("", nextPage) }
                // A new stream shifts the pages, so an entry can come twice.
                val known = loaded.mapTo(HashSet()) { it.id }
                loaded += page.streams.filter { known.add(it.id) }
                hasMore = page.hasMore
                nextPage++
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                error = failure.message ?: failure.toString()
            } finally {
                loading = false
            }
        }
    }
}
