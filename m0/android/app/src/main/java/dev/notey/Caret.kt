package dev.notey

import uniffi.notey_ffi.EditorBlock

/** Where the changed part of [new] ends, never inside an emoji. */
internal fun changedEnd(old:String, new:String):Int {
    val prefix = old.commonPrefixWith(new).length
    val suffix = old.substring(prefix).commonSuffixWith(new.substring(prefix)).length
    return new.length - suffix
}

/** Position of a line break just typed before [caret], or null. */
internal fun enterAt(old:String, new:String, caret:Int):Int? =
    (caret-1).takeIf { new.getOrNull(it)=='\n' && new.count { c -> c=='\n' }==old.count { c -> c=='\n' }+1 }

/** The text being typed in, valid only for this exact [body]. */
internal class Held(val body:String, val start:Int, val end:Int)

/** Keeps the text being typed in as one block. Moving to a new field mid-word makes keyboards drop letters. */
internal fun hold(blocks:List<EditorBlock>, held:Held?):List<EditorBlock> {
    if(held==null) return blocks
    val inside = blocks.filter { it.end>=held.start && it.start<=held.end }
    if(inside.isEmpty()) return blocks
    // A new code fence can swallow later text, which must stay on the page.
    val one = EditorBlock(minOf(held.start,inside.first().start),maxOf(held.end,inside.last().end),
        -1,false,inside.size==1 && inside[0].heading)
    return blocks.takeWhile { it.end<held.start } + one + blocks.takeLastWhile { it.start>held.end }
}
