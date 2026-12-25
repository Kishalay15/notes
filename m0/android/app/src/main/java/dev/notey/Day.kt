package dev.notey

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale

// The calendar works in UTC midnights. Using the phone's zone here would shift the day.
internal fun dayMillis(day:String):Long? =
    runCatching { LocalDate.parse(day).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli() }.getOrNull()

internal fun millisDay(millis:Long):String = Instant.ofEpochMilli(millis).atZone(ZoneOffset.UTC).toLocalDate().toString()

internal fun dayLabel(day:String):String =
    runCatching { LocalDate.parse(day).format(DateTimeFormatter.ofPattern("EEE, d MMM yyyy",Locale.ENGLISH)) }.getOrDefault("")
