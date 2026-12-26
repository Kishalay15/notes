package dev.notey

import android.os.Build
import androidx.compose.runtime.*
import androidx.compose.ui.text.TextRange
import kotlinx.coroutines.*
import uniffi.notey_ffi.LocalDraft
import uniffi.notey_ffi.EditHistory
import uniffi.notey_ffi.NoteEntry
import uniffi.notey_ffi.TextStyles
import uniffi.notey_ffi.TextSpan
import uniffi.notey_ffi.FormatButton
import uniffi.notey_ffi.pressButton

// One writer for the application lifetime, including Activity recreation.
object DraftSession {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val saves = SaveQueue(scope)
    private data class Navigation(val list: Boolean, val target: String?)
    private var navigation: Navigation? = null
    var notes by mutableStateOf<List<NoteEntry>?>(null)
        private set
    var title by mutableStateOf("")
        private set
    var id by mutableStateOf("")
        private set
    var date by mutableStateOf("")
        private set
    private lateinit var vault: LocalDraft
    private var lookup: Job? = null
    var trash by mutableStateOf(false)
        private set
    var query by mutableStateOf("")
        private set
    private lateinit var history: EditHistory
    var canUndo by mutableStateOf(false)
        private set
    var canRedo by mutableStateOf(false)
        private set

    // The cursor in the whole body. Null leaves focus alone.
    var caret by mutableStateOf<TextRange?>(null)
        private set
    // How the next typed text looks. Null continues the text before it.
    var typing by mutableStateOf<TextStyles?>(null)
        private set

    private fun resetHistory() {
        move(null)
        if (::history.isInitialized) history.close()
        history = EditHistory(title, body)
        history.setCache(cachePath)
        canUndo = false
        canRedo = false
    }

    fun step(redo: Boolean) {
        if (!ready || notes != null) return
        val revision = history.step(redo)
        move(if (revision.text == body) null else TextRange(changedEnd(body, revision.text)))
        title = revision.title
        body = revision.text
        warning = ""
        changed()
    }

    private var started = false
    var ready by mutableStateOf(false)
        private set
    var body by mutableStateOf("")
        private set
    var trashCount by mutableStateOf(0)
        private set
    var status by mutableStateOf("Opening…")
        private set
    var notice by mutableStateOf("")
        private set
    var warning by mutableStateOf("")
        private set

    private lateinit var cachePath:String
    fun open(root: String, cache:String) {
        cachePath=cache
        if (started) return
        started = true
        scope.launch {
            val draft = try {
                withContext(Dispatchers.IO) {
                    val file = LocalDraft.editor(root, Build.MODEL)
                    file to file.body()
                }
            } catch (e: Exception) {
                status = "Open error · ${e.message}"
                started = false
                return@launch
            }
            vault = draft.first
            notice = vault.recoveryMessages().firstOrNull().orEmpty()
            launch {
                while (isActive) {
                    delay(86_400_000)
                    try {
                        val removed = withContext(Dispatchers.IO) { vault.maintainTrash() }
                        if (removed > 0uL && trash && notes != null && ready) library(true)
                    } catch (e: Exception) {
                        notice = "Trash maintenance failed · ${e.message}"
                    }
                }
            }
            id = draft.first.noteId()
            title = draft.first.title()
            body = draft.second
            date = vault.date()
            resetHistory()
            ready = true
            status = "Saved"
            try {
                notice=withContext(Dispatchers.IO) {
                    vault.finishChecks()
                    vault.recoveryMessages().joinToString("\n")
                }
            } catch(e:Exception) { notice="Vault check failed · ${e.message}" }
            for (version in saves.writes) {
                if (version != saves.revision || (!saves.dirty && navigation == null)) continue
                val action = navigation
                val sourceId = id
                val heading = title
                val snapshot = body
                try {
                    val file = draft.first
                    // A blank note takes its day from the first save.
                    if (saves.dirty) date = withContext(Dispatchers.IO) {
                        file.saveNote(sourceId, heading, snapshot)
                        file.date()
                    }
                    if (!saves.saved(version)) continue
                    if (action != null) {
                        if (action.list) {
                            trash = false
                            query = ""
                            status = "Loading library…"
                            trashCount = withContext(Dispatchers.IO) { file.trashCount().toInt() }
                            notes = withContext(Dispatchers.IO) { file.notes() }
                        } else {
                            val next = withContext(Dispatchers.IO) {
                                file.select(action.target)
                                Triple(file.noteId(), file.title(), file.body())
                            }
                            val reset = id != next.first || title != next.second || body != next.third
                            id = next.first
                            title = next.second
                            body = next.third
                            date = file.date()
                            if (reset) resetHistory()
                            notes = null
                            warning = ""
                        }
                        navigation = null
                        ready = true
                    }
                    if (version == saves.revision) status = "Saved"
                } catch (e: Exception) {
                    if (version == saves.revision) {
                        navigation = null
                        ready = true
                        if (!saves.dirty) {
                            status = "Open error · ${e.message}"
                            continue
                        }
                        status = "Save error · ${e.message} · Retrying"
                        saves.retry()
                    }
                }
            }
        }
    }

    fun navigate(list: Boolean, target: String? = null) {
        if (!ready) return
        lookup?.cancel()
        ready = false
        navigation = Navigation(list, target)
        status = if (saves.dirty) "Saving…" else "Opening…"
        saves.navigate()
    }

    fun search(text: String) {
        if (!ready || notes == null || trash) return
        query = text
        lookup?.cancel()
        lookup = scope.launch {
            delay(120)
            try {
                notes = withContext(Dispatchers.IO) { vault.findNotes(text, false) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                status = "Search error · ${e.message}"
            }
        }
    }

    // The note just moved to Trash, while the list still offers to undo that.
    var trashed by mutableStateOf<String?>(null)

    // Only runs from the list, after navigation has flushed the editor.
    fun library(showTrash: Boolean, operation: (LocalDraft) -> String = { "Saved" }) {
        if (!ready || notes == null) return
        lookup?.cancel()
        ready = false
        status = "Working…"
        scope.launch {
            try {
                val message = withContext(Dispatchers.IO) { operation(vault) }
                val rows = withContext(Dispatchers.IO) { vault.findNotes("", showTrash) }
                query = ""
                trashCount = if (showTrash) rows.size else withContext(Dispatchers.IO) { vault.trashCount().toInt() }
                notes = rows
                trash = showTrash
                status = message
            } catch (e: Exception) {
                status = "Error · ${e.message}"
            } finally {
                if (vault.noteId() != id) {
                    id = vault.noteId()
                    title = vault.title()
                    body = vault.body()
                    date = vault.date()
                    resetHistory()
                }
                ready = true
            }
        }
    }

    fun rename(noteId: String, text: String) {
        if (!ready || noteId != id || title == text) return
        if (text.codePointCount(0, text.length) > 200 || '\n' in text || '\r' in text) {
            warning = "Use a single-line title up to 200 characters"
            return
        }
        warning = ""
        move(null)
        title = text
        changed()
    }

    fun changeDate(noteId: String, day: String) {
        if (!ready || noteId != id) return
        scope.launch {
            try {
                withContext(Dispatchers.IO) { vault.setDate(noteId, day) }
                if (noteId == id) date = day
            } catch (e: Exception) {
                warning = "Date not changed · ${e.message}"
            }
        }
    }

    fun move(to: TextRange?) {
        // Keyboards repeat the cursor they already have.
        if (to == caret) return
        caret = to
        typing = null
    }

    val selection get() = caret?.let { TextSpan(it.min.toUInt(), it.max.toUInt()) }

    /** False when the button does not apply here. */
    fun press(button: FormatButton): Boolean {
        if (!ready) return false
        val edited = runCatching { pressButton(body, selection, typing, button) }.getOrNull() ?: return false
        val at = TextRange(edited.start.toInt(), edited.end.toInt())
        if (edited.text != body) edit(id, edited.text, at, edited.typing)
        else {
            caret = at
            typing = edited.typing
        }
        return true
    }

    fun edit(noteId: String, text: String, at: TextRange? = null, look: TextStyles? = null) {
        if (noteId != id) return
        if (!ready) return
        val size = text.codePointCount(0, text.length)
        warning = when {
            size > 2_000_000 -> "Two million character limit reached"
            size > 200_000 -> "Large note · Editing may slow down"
            else -> ""
        }
        if (size > 2_000_000 || text == body) return
        caret = at
        typing = look
        body = text
        changed()
    }

    private fun changed() {
        history.record(title, body)
        if(history.historyWarning()) warning="Undo history was cleared after a storage error"
        canUndo = history.canUndo()
        canRedo = history.canRedo()
        saves.changed()
        status = "Saving…"
    }

    /** Waits until everything typed is on the device. */
    suspend fun saved(): Boolean {
        flush()
        return withTimeoutOrNull(10_000) {
            while (saves.dirty || !ready) delay(50)
            true
        } ?: false
    }

    fun flush() {
        if (saves.dirty) saves.flush()
    }
}
