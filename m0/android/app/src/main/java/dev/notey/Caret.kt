package dev.notey

import uniffi.notey_ffi.EditorBlock
import uniffi.notey_ffi.ShownText
import uniffi.notey_ffi.Sign
import androidx.compose.ui.text.input.OffsetMapping

/** Where the changed part of [new] ends, never inside an emoji. */
internal fun changedEnd(old:String, new:String):Int {
    val prefix = old.commonPrefixWith(new).length
    val suffix = old.substring(prefix).commonSuffixWith(new.substring(prefix)).length
    return new.length - suffix
}

/** The source position of a position in the typed text. */
internal fun ShownText.source(at:Int):Int {
    val from=shifts.last { it.shown.toInt()<=at }
    return from.source.toInt()+at-from.shown.toInt()
}

/** The typed position of a source position. Inside hidden symbols, the one before them. */
internal fun ShownText.visible(at:Int):Int {
    val index=shifts.indexOfLast { it.source.toInt()<=at }
    val from=shifts[index].shown.toInt()
    val next=shifts.getOrNull(index+1)?.shown?.toInt() ?: (text.length+1)
    return minOf(from+at-shifts[index].source.toInt(),maxOf(from,next-1))
}

/** Bullets and numbers are drawn around the typed text: text added after Enter would restart the keyboard. */
internal class Drawn(private val signs:List<Sign>):OffsetMapping {
    override fun originalToTransformed(offset:Int)=
        offset+signs.takeWhile { it.at.toInt()<=offset }.sumOf { it.length.toInt() }
    override fun transformedToOriginal(offset:Int):Int {
        var added=0
        for(sign in signs) {
            val start=sign.at.toInt()+added
            if(offset<start) break
            if(offset<start+sign.length.toInt()) return sign.at.toInt()
            added+=sign.length.toInt()
        }
        return offset-added
    }
}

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
