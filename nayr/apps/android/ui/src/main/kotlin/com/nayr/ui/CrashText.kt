package com.nayr.ui

/** Turns a throwable into the three lines the error card shows. */
object CrashText {
    fun describe(e: Throwable): Triple<String, String, List<String>> {
        val kind = e.javaClass.name
        val message = e.message ?: ""
        val frames = e.stackTrace.take(6).map {
            val cls = it.className.substringAfterLast('.')
            "at $cls.${it.methodName}(${it.fileName}:${it.lineNumber})"
        }
        return Triple(kind, message, frames)
    }
}
