package dev.notey

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.notey_ffi.EditorBlock
import uniffi.notey_ffi.Shift
import uniffi.notey_ffi.Sign
import uniffi.notey_ffi.ShownText

class CaretTest {
    @Test fun undoLeavesTheCaretAfterWhatChanged() {
        assertEquals(3, changedEnd("abc def", "abX def"))
        assertEquals(2, changedEnd("abXX", "ab"))
        assertEquals(4, changedEnd("aa", "aaaa"))
        assertEquals(0, changedEnd("", ""))
        // These emoji share their second half, which must not be split.
        assertEquals(2, changedEnd("\uD83D\uDE00", "\uD83C\uDE00"))
    }

    @Test fun typingStaysInOneBlockAndHidesNothing() {
        fun block(start:Int,end:Int,marker:Int=-1,heading:Boolean=false)=EditorBlock(start,end,marker,false,heading)
        // "- [ ] a", "one", "# H", "x", "- [ ] b"
        val blocks=listOf(block(6,7,2),block(8,11),block(14,15,heading=true),block(16,17),block(24,25,20))
        assertEquals(listOf(blocks[0],block(8,17),blocks[4]),hold(blocks,Held("",8,17)))
        assertEquals(blocks,hold(blocks,null))
        // A lone "# " stays in one field while typing, in heading style.
        assertEquals(listOf(block(0,2,heading=true)),hold(listOf(block(2,2,heading=true)),Held("",0,2)))
        // An opened code fence reaches past the held text.
        assertEquals(listOf(block(0,30)),hold(listOf(block(0,30)),Held("",0,3)))
    }

    @Test fun caretsSkipHiddenSymbols() {
        // "- a **b**\n- c" is typed as "a b\nc" and drawn as "\u2022 a b\n\u2022 c".
        val shifts=listOf(0 to 0,0 to 2,3 to 7,4 to 10,4 to 12).map { Shift(it.first.toUInt(),it.second.toUInt()) }
        val signs=listOf(Sign(0u,2u),Sign(4u,2u))
        val shown=ShownText("a b\nc",emptyList(),signs,shifts)
        assertEquals(listOf(2,3,4,7,12,13),(0..5).map(shown::source))
        assertEquals((0..5).toList(),(0..5).map { shown.visible(shown.source(it)) })
        // Inside a mark, before the first sign, and inside the second.
        assertEquals(listOf(2,0,4,4),listOf(6,1,10,11).map(shown::visible))
        val drawn=Drawn(signs)
        assertEquals(listOf(2,3,4,5,8,9),(0..5).map(drawn::originalToTransformed))
        assertEquals(listOf(0,0,0,1,2,3,4,4,4,5),(0..9).map(drawn::transformedToOriginal))
    }
}
