package dev.notey

import kotlinx.coroutines.test.runTest
import org.junit.Assert.*
import org.junit.Test

@OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
class SaveQueueTest {
    @Test fun pauseFlushesLatestEditWithoutWaitingForDebounce() = runTest {
        val saves = SaveQueue(this)
        saves.changed()
        saves.changed()
        saves.flush()
        assertEquals(2L, saves.writes.tryReceive().getOrThrow())
        testScheduler.advanceUntilIdle()
        assertTrue(saves.writes.tryReceive().isFailure)
    }

    @Test fun rapidSwitchInvalidatesInFlightSaveAndCancelsDelayedWrite() = runTest {
        val saves = SaveQueue(this)
        saves.changed()
        val old = saves.writes.receive()
        saves.changed()
        saves.navigate()
        assertFalse(saves.saved(old))
        assertTrue(saves.dirty)
        assertTrue(saves.saved(saves.writes.receive()))
        assertFalse(saves.dirty)
        saves.navigate()
        assertTrue(saves.saved(saves.writes.receive()))
        testScheduler.advanceUntilIdle()
        assertTrue(saves.writes.tryReceive().isFailure)
    }

    @Test fun failedSaveRetriesAndNewEditSupersedesBackoff() = runTest {
        val saves = SaveQueue(this)
        saves.changed()
        saves.flush()
        val first = saves.writes.receive()
        saves.retry()
        assertEquals(first, saves.writes.receive())
        assertEquals(1000L, testScheduler.currentTime)
        saves.retry()
        saves.changed()
        assertEquals(first + 1, saves.writes.receive())
        assertEquals(1350L, testScheduler.currentTime)
        testScheduler.advanceUntilIdle()
        assertTrue(saves.writes.tryReceive().isFailure)
    }

    @Test fun retryDelayCapsAtThirtySecondsAndResetsAfterSuccess() = runTest {
        val saves = SaveQueue(this)
        saves.changed()
        val version = saves.writes.receive()
        for (delay in listOf(1000L, 2000L, 5000L, 10000L, 30000L, 30000L)) {
            val start = testScheduler.currentTime
            saves.retry()
            assertEquals(version, saves.writes.receive())
            assertEquals(delay, testScheduler.currentTime - start)
        }
        assertTrue(saves.saved(version))
        saves.changed()
        val next = saves.writes.receive()
        val start = testScheduler.currentTime
        saves.retry()
        assertEquals(next, saves.writes.receive())
        assertEquals(1000L, testScheduler.currentTime - start)
    }
}
