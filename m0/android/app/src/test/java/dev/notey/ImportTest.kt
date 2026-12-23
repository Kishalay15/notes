package dev.notey

import java.io.OutputStream
import org.junit.Assert.*
import org.junit.Test

class ImportTest {
    @Test fun rejectOversizeTextBeforeWritingExtraBytes() {
        val limit = 32 * 1024 * 1024
        val data = ByteArray(limit + 1)
        var written = 0
        val sink = object : OutputStream() {
            override fun write(b: Int) = error("Expected buffered writes")
            override fun write(b: ByteArray, off: Int, len: Int) { written += len }
        }
        assertThrows(IllegalStateException::class.java) {
            copyImport("a.json", data.inputStream(), sink) { Long.MAX_VALUE }
        }
        assertEquals(limit, written)
        copyImport("a.ZIP", data.inputStream(), sink) { Long.MAX_VALUE }
        assertEquals(2 * limit + 1, written)
    }

    @Test fun stopZipWhenSpaceDrops() {
        val output = java.io.ByteArrayOutputStream()
        assertThrows(IllegalStateException::class.java) {
            copyImport("a.zip", ByteArray(256 * 1024).inputStream(), output) {
                if (output.size() == 0) Long.MAX_VALUE else 32L * 1024 * 1024
            }
        }
        assertTrue(output.size() in 1 until 256 * 1024)
    }
}
