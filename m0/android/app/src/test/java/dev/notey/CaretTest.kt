package dev.notey

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.notey_ffi.EditorBlock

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
        // A lone "# " keeps its marks while typing, in heading style.
        assertEquals(listOf(block(0,2,heading=true)),hold(listOf(block(2,2,heading=true)),Held("",0,2)))
        // An opened code fence reaches past the held text.
        assertEquals(listOf(block(0,30)),hold(listOf(block(0,30)),Held("",0,3)))
    }

    @Test fun onlyATypedLineBreakCountsAsEnter() {
        assertEquals(3, enterAt("Tea", "Tea\n", 4))
        // The keyboard may correct the word in the same step.
        assertEquals(3, enterAt("Teh", "The\n", 4))
        assertEquals(null, enterAt("Tea", "Teas", 4))
        assertEquals(null, enterAt("a\nb", "a\n", 2))
        assertEquals(null, enterAt("", "a\nb\n", 4))
    }
}
