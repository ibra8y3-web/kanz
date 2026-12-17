package com.nayr.app

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import com.nayr.ui.Screens

/** The card the crash handler shows: what threw, where, and a way out. */
class ErrorActivity : NayrActivity() {
    companion object {
        const val EXTRA_KIND = "kind"
        const val EXTRA_MESSAGE = "message"
        const val EXTRA_FRAMES = "frames"
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val kind = intent.getStringExtra(EXTRA_KIND) ?: "java.lang.Throwable"
        val message = intent.getStringExtra(EXTRA_MESSAGE) ?: ""
        val frames = intent.getStringExtra(EXTRA_FRAMES)?.split("\n")?.filter { it.isNotBlank() } ?: emptyList()
        setContentView(
            Screens.error(
                this,
                Screens.Error(kind = kind, message = message, frames = frames),
                Screens.ErrorActions(
                    onCopy = {
                        val text = Crash.last(this) ?: "$kind: $message\n" + frames.joinToString("\n")
                        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                        cm.setPrimaryClip(ClipData.newPlainText("NAYR crash", text))
                    },
                    onRestart = {
                        val i = android.content.Intent(this, MainActivity::class.java)
                            .addFlags(android.content.Intent.FLAG_ACTIVITY_CLEAR_TASK or android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
                        startActivity(i)
                        finish()
                    },
                    onClose = { finish() },
                ),
            ),
        )
    }
}
