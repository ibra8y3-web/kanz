package com.nayr.app

import android.app.Application
import android.content.Context
import android.content.Intent
import java.io.File
import java.io.PrintWriter
import java.io.StringWriter
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Catches anything that would close the app, writes the whole trace to app
 * storage, and opens a readable card instead of disappearing.
 */
object Crash {
    private const val DIR = "crash"
    private const val LAST = "last.txt"

    /** The card's content: exception class, message, top frames. */
    fun describe(e: Throwable): Triple<String, String, List<String>> = com.nayr.ui.CrashText.describe(e)

    fun full(t: Thread, e: Throwable): String {
        val sw = StringWriter()
        PrintWriter(sw).use { w ->
            w.println("time: " + SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date()))
            w.println("thread: " + t.name)
            e.printStackTrace(w)
        }
        return sw.toString()
    }

    fun write(ctx: Context, text: String) {
        runCatching {
            val dir = File(ctx.filesDir, DIR).apply { mkdirs() }
            File(dir, LAST).writeText(text)
        }
    }

    fun last(ctx: Context): String? = runCatching {
        File(File(ctx.filesDir, DIR), LAST).takeIf { it.exists() }?.readText()
    }.getOrNull()

    fun install(app: Application) {
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            runCatching { write(app, full(thread, error)) }
            runCatching {
                val (kind, message, frames) = describe(error)
                val i = Intent(app, ErrorActivity::class.java).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
                    putExtra(ErrorActivity.EXTRA_KIND, kind)
                    putExtra(ErrorActivity.EXTRA_MESSAGE, message)
                    putExtra(ErrorActivity.EXTRA_FRAMES, frames.joinToString("\n"))
                }
                app.startActivity(i)
            }
            // The process is still going down; the card is what the user sees
            // when they come back. Never swallow the original handling.
            if (previous != null) {
                previous.uncaughtException(thread, error)
            } else {
                android.os.Process.killProcess(android.os.Process.myPid())
                kotlin.system.exitProcess(10)
            }
        }
    }
}
