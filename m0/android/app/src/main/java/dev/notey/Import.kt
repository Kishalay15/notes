package dev.notey

import java.io.InputStream
import java.io.OutputStream

private const val TEXT_LIMIT = 32L * 1024 * 1024
private const val CACHE_RESERVE = 64L * 1024 * 1024

internal fun copyImport(name: String, input: InputStream, output: OutputStream, free: () -> Long) {
    val zip = name.endsWith(".zip", ignoreCase = true)
    val buffer = ByteArray(64 * 1024)
    var copied = 0L
    while (true) {
        val count = input.read(buffer)
        if (count < 0) return
        check(count > 0) { "Cannot read file" }
        copied += count
        check(zip || copied <= TEXT_LIMIT) { "Text and JSON imports are limited to 32 MiB" }
        check(free() >= CACHE_RESERVE + count) { "Import needs 64 MiB of free space left on device" }
        output.write(buffer, 0, count)
    }
}
