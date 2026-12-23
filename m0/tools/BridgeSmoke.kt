import uniffi.notey_ffi.*

fun main() {
    EditHistory("", "old").use { history ->
        history.record("", "new")
        check(history.step(false).text == "old")
        check(history.step(true).text == "new")
    }
    var received = false
    inspectNote("नोट\n- [x] done\n- [ ] next", object : PreviewListener {
        override fun previewReady(lines: ULong, tasks: ULong) {
            check(lines == 3uL && tasks == 2uL)
            received = true
        }
    })
    check(received)
    val vault = java.nio.file.Files.createTempDirectory("notey-test").toFile()
    val note = "नोट 📝\n- [ ] next"
    LocalDraft(vault.path, "test").use { it.save(note) }
    LocalDraft(vault.path, "test").use { check(it.body() == note) }
    LocalDraft(vault.path, "test").use { file ->
        val first = file.noteId()
        file.saveNote(first, "First", note)
        file.select(null)
        file.saveNote(file.noteId(), "Second", "second body")
        check(file.notes().size == 2)
        file.select(first)
        check(file.body() == note && file.title() == "First")
        check(file.findNotes("body", false).single().title == "Second")
        file.setTrashed(first,true)
        check(file.findNotes("",true).single().id == first)
        file.setTrashed(first,false)
        check(file.importFile("Sample.md","sample".toByteArray()).startsWith("1 imported"))
        check(file.exportZip().take(2) == listOf(80.toByte(),75.toByte()))
    }
    check(vault.deleteRecursively())
    println("Kotlin → Rust → Kotlin passed")
}
