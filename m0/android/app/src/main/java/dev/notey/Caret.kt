package dev.notey

/** Where the changed part of [new] ends, never inside an emoji. */
internal fun changedEnd(old:String, new:String):Int {
    val prefix = old.commonPrefixWith(new).length
    val suffix = old.substring(prefix).commonSuffixWith(new.substring(prefix)).length
    return new.length - suffix
}

/** Position of a line break just typed before [caret], or null. */
internal fun enterAt(old:String, new:String, caret:Int):Int? =
    (caret-1).takeIf { new.getOrNull(it)=='\n' && new.count { c -> c=='\n' }==old.count { c -> c=='\n' }+1 }
