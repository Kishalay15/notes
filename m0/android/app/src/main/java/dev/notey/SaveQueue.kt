package dev.notey

import kotlinx.coroutines.*
import kotlinx.coroutines.channels.Channel

// Confined to the main dispatcher. A stale save cannot clear a newer edit.
internal class SaveQueue(private val scope: CoroutineScope) {
    val writes = Channel<Long>(Channel.CONFLATED)
    private var pending: Job? = null
    private val delays = longArrayOf(1000, 2000, 5000, 10000, 30000)
    private var failures = 0
    var revision = 0L
        private set
    var dirty = false
        private set

    fun changed() {
        revision++
        dirty = true
        schedule(350)
    }

    fun navigate() {
        revision++
        flush()
    }

    fun saved(version: Long): Boolean {
        if (version != revision) return false
        failures = 0
        dirty = false
        return true
    }

    fun retry() {
        schedule(delays[failures])
        if (failures < delays.lastIndex) failures++
    }

    private fun schedule(ms: Long) {
        pending?.cancel()
        pending = scope.launch {
            delay(ms)
            writes.trySend(revision)
        }
    }

    fun flush() {
        pending?.cancel()
        writes.trySend(revision)
    }
}
