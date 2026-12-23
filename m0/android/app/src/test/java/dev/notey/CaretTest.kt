package dev.notey

import org.junit.Assert.assertEquals
import org.junit.Test

class CaretTest {
    @Test fun undoLeavesTheCaretAfterWhatChanged() {
        assertEquals(3, changedEnd("abc def", "abX def"))
        assertEquals(2, changedEnd("abXX", "ab"))
        assertEquals(4, changedEnd("aa", "aaaa"))
        assertEquals(0, changedEnd("", ""))
        // These emoji share their second half, which must not be split.
        assertEquals(2, changedEnd("\uD83D\uDE00", "\uD83C\uDE00"))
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
