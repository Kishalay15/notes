package dev.notey

import android.content.Context
import android.content.Intent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import kotlinx.coroutines.*
import uniffi.notey_ffi.Update
import uniffi.notey_ffi.askUpdateLater
import uniffi.notey_ffi.findUpdate
import uniffi.notey_ffi.shouldAskUpdate
import uniffi.notey_ffi.updateProblem
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/** Offers new releases from GitHub. Only a plain request for the public list leaves the phone. */
object Updater {
    var found by mutableStateOf<Update?>(null)
        private set
    /** The popup should appear by itself at the next quiet moment. */
    var asking by mutableStateOf(false)
        private set
    var shown by mutableStateOf(false)
        private set
    var progress by mutableStateOf<Float?>(null)
        private set
    var installing by mutableStateOf(false)
        private set
    var problem by mutableStateOf("")
        private set

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private lateinit var app: Context
    private var download: Job? = null
    private var allowed = true
    private var resumed = false
    private val folder get() = app.cacheDir.resolve("update")
    private val later get() = app.filesDir.resolve("update-later").absolutePath
    private fun now() = (System.currentTimeMillis() / 1000).toULong()

    fun start(context: Context) {
        if (::app.isInitialized || BuildConfig.UPDATES.isEmpty()) return
        app = context.applicationContext
        scope.launch {
            while (isActive) {
                // Offline is normal here. The next round tries again.
                if (!shown) runCatching { check() }
                delay(6 * 60 * 60 * 1000L)
            }
        }
    }

    private suspend fun check() {
        val current = app.packageManager.getPackageInfo(app.packageName, 0).versionName.orEmpty()
        val (update, ask) = withContext(Dispatchers.IO) {
            val connection = connect(BuildConfig.UPDATES)
            val list = try { connection.inputStream.use { it.readBytes().decodeToString() } } finally { connection.disconnect() }
            val update = findUpdate(list, current, ".apk")
            if (update == null) folder.deleteRecursively()
            update to (update != null && shouldAskUpdate(later, update.version, now()))
        }
        if (shown) return
        found = update
        asking = ask
    }

    private fun connect(address: String) = (URL(address).openConnection() as HttpURLConnection).apply {
        connectTimeout = 15_000
        readTimeout = 20_000
        setRequestProperty("User-Agent", "Notey")
        if (responseCode != 200) {
            disconnect()
            error("The server answered $responseCode")
        }
    }

    fun show() {
        asking = false
        problem = ""
        shown = true
    }

    fun notNow() {
        shown = false
        val version = found?.version ?: return
        // Forgetting this only means asking again sooner.
        scope.launch(Dispatchers.IO) { runCatching { askUpdateLater(later, version, now()) } }
    }

    fun cancel() {
        download?.cancel()
        progress = null
    }

    fun update() {
        val update = found ?: return
        val previous = download
        problem = ""
        progress = 0f
        download = scope.launch {
            previous?.join()
            progress = 0f
            try {
                val file = withContext(Dispatchers.IO) { fetch(update) }
                check(DraftSession.saved()) { "Your note could not be saved, so nothing was installed." }
                // Android opens the installer only while Notey is on screen.
                while (!resumed) delay(200)
                allowed = app.packageManager.canRequestPackageInstalls()
                installing = true
                val uri = FileProvider.getUriForFile(app, app.packageName + ".update", file)
                app.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK))
            } catch (e: CancellationException) {
                // The last piece may have moved the bar after Cancel hid it.
                progress = null
                throw e
            } catch (e: java.io.IOException) {
                problem = "The download stopped. Check your internet connection."
            } catch (e: Exception) {
                installing = false
                problem = e.message ?: "The update could not be installed."
            }
            progress = null
        }
    }

    fun paused() { resumed = false }

    /** Also runs after Android's installer, with this version still there. */
    fun resumed() {
        resumed = true
        if (!installing) return
        installing = false
        // Android goes back to Notey, not to its installer, once installs are allowed.
        if (!allowed && app.packageManager.canRequestPackageInstalls()) return update()
        problem = "The update was not installed."
    }

    private suspend fun fetch(update: Update): File {
        val file = folder.resolve("Notey-${update.version}.apk")
        if (updateProblem(file.path, update) == null) return file
        folder.deleteRecursively()
        folder.mkdirs()
        // Test builds get the same file from their own server.
        val address = if (BuildConfig.UPDATES.startsWith("https://")) update.url
            else BuildConfig.UPDATES.substringBeforeLast('/') + "/" + update.url.substringAfterLast('/')
        val connection = connect(address)
        try {
            connection.inputStream.use { input ->
                file.outputStream().use { output ->
                    val part = ByteArray(65_536)
                    var done = 0L
                    while (done <= update.size.toLong()) {
                        val count = input.read(part)
                        currentCoroutineContext().ensureActive()
                        if (count < 0) break
                        output.write(part, 0, count)
                        done += count
                        progress = (done.toFloat() / update.size.toLong()).coerceAtMost(1f)
                    }
                }
            }
        } finally { connection.disconnect() }
        updateProblem(file.path, update)?.let { file.delete(); error(it) }
        return file
    }
}
