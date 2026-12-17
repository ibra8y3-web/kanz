package com.nayr.app

import android.os.Bundle
import android.os.Handler
import android.os.Looper
import com.nayr.ui.Screens
import nayr.sdk.Nayr

/** Write text, watch the frames it becomes, then show them full screen. */
class CreateActivity : NayrActivity() {
    private var contentType = Nayr.ContentType.TEXT
    private var emblem: ByteArray? = null
    private val handler = Handler(Looper.getMainLooper())
    private var text = ""
    private var frames: List<ByteArray> = emptyList()
    private var index = 0
    private var playing = true
    private var speedMs = 700
    private var status = ""
    private var error: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        text = intent.getStringExtra("text") ?: ""
        rebuild()
        if (text.isEmpty()) {
            text = "مرحبًا، هذه رسالة ناير."
            rebuild()
        }
    }

    private fun rebuild() {
        encode()
        val width = minOf(resources.displayMetrics.widthPixels, 900)
        // The circular emblem is the only static format the app shows. A payload
        // that does not fit is reported, never quietly turned into the old grid.
        val built = com.nayr.ui.CodeImage.stream(contentType, text)
        val emblemStream = built.getOrNull()
        emblem = emblemStream
        error = built.exceptionOrNull()?.let { it.message ?: "تعذّر توليد الرمز" }
        val preview = emblemStream?.let {
            runCatching { com.nayr.ui.CodeImage.bitmap(it, width) }.getOrNull()
        }
        setContentView(
            Screens.create(
                this,
                Screens.Create(
                    text = text,
                    contentType = contentType,
                    frames = frames.size,
                    bytes = frames.sumOf { it.size },
                    preview = preview,
                    playing = playing,
                    speedMs = speedMs,
                    status = status,
                    error = error,
                    emblem = emblem != null,
                ),
                Screens.CreateActions(
                    onTextChanged = { t ->
                        if (t != text) {
                            text = t
                            index = 0
                            rebuild()
                        }
                    },
                    onType = { t -> contentType = t; rebuild() },
                    onMotion = {
                        if (text.isNotEmpty()) {
                            startActivity(
                                android.content.Intent(this, DisplayActivity::class.java)
                                    .putExtra("text", text)
                                    .putExtra("type", contentType.code)
                                    .putExtra("motion", true),
                            )
                        }
                    },
                    onTogglePlay = { playing = !playing; rebuild() },
                    onSpeed = { speedMs = it; rebuild() },
                    onSave = {
                        if (frames.isNotEmpty()) {
                            Store.add(this, Entry(System.currentTimeMillis(), "sent", frames.size, text))
                            status = "حُفظ في السجل"
                            rebuild()
                        }
                    },
                    onFullScreen = {
                        if (frames.isNotEmpty()) {
                            startActivity(
                                android.content.Intent(this, DisplayActivity::class.java)
                                    .putExtra("text", text)
                                    .putExtra("speed", speedMs)
                                    // The emblem carries the payload, so the
                                    // full-screen view must show that, not the grid.
                                    .putExtra("emblem", emblem != null)
                                    .putExtra("type", contentType.code),
                            )
                        }
                    },
                ),
                onBack = { finish() },
            ),
        )
        scheduleTick()
    }

    private fun encode() {
        error = null
        if (text.isEmpty()) {
            frames = emptyList()
            status = "اكتب نصًا ليُحوَّل إلى إطارات"
            return
        }
        runCatching { Nayr.encodeSequence(payloadText()) }
            .onSuccess { seq ->
                frames = Nayr.frames(seq.buffer)
                if (index >= frames.size) index = 0
                status = "إطار واحد يحمل ${Nayr.maxTextBytes()} بايت · السرعة ${speedMs} مللي ثانية"
            }
            .onFailure { e ->
                frames = emptyList()
                error = "تعذّر الترميز: ${e.message}"
            }
    }

    private fun payloadBytes(): ByteArray = payloadText().toByteArray()

    private fun payloadText(): String = when (contentType) {
        Nayr.ContentType.VCARD ->
            if (text.startsWith("BEGIN:VCARD")) text
            else "BEGIN:VCARD\nFN:" + text + "\nEND:VCARD"
        else -> text
    }

    private fun scheduleTick() {
        handler.removeCallbacksAndMessages(null)
        if (!playing || frames.size <= 1) return
        handler.postDelayed(object : Runnable {
            override fun run() {
                if (isFinishing) return
                index = (index + 1) % frames.size
                rebuild()
            }
        }, speedMs.toLong())
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }
}
