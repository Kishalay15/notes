package dev.notey

import java.util.TimeZone
import org.junit.Assert.assertEquals
import org.junit.Test

class DayTest {
    @Test fun pickedDayNeverShifts() {
        val before = TimeZone.getDefault()
        try {
            for (zone in listOf("Asia/Kolkata", "America/Los_Angeles")) {
                TimeZone.setDefault(TimeZone.getTimeZone(zone))
                assertEquals("2026-12-25", millisDay(dayMillis("2026-12-25")!!))
                assertEquals(1798156800000, dayMillis("2026-12-25"))
            }
        } finally { TimeZone.setDefault(before) }
        assertEquals(null, dayMillis(""))
    }
}
