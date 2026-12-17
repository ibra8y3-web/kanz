package com.nayr.app

import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import nayr.sdk.Nayr

/** Full-screen, full-brightness playback of the frames for another phone's camera. */
class DisplayActivity : NayrActivity() {
    private val handler = Handler(Looper.getMainLooper())
    private var index = 0
    private var frames: List<ByteArray> = emptyList()
    private var speed = 700L
    private var player: Nayr.MotionPlayer? = null
    private var motionMode = false
    private var emblemMode = false
    private var emblemStream: ByteArray? = null
    private lateinit var image: ImageView
    private lateinit var caption: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val text = intent.getStringExtra("text") ?: return finish()
        speed = (intent.getIntExtra("speed", 700)).toLong()
        val motion = intent.getBooleanExtra("motion", false)
        emblemMode = intent.getBooleanExtra("emblem", false)
        if (motion) {
            val type = Nayr.ContentType.of(intent.getIntExtra("type", 1))
            val stream = runCatching { Nayr.motionStream(type, null, text.toByteArray()) }.getOrElse { return finish() }
            player = Nayr.MotionPlayer(stream)
            motionMode = true
            speed = 33
        } else if (emblemMode) {
            // The same mark the create screen shows, drawn in its published
            // colours. The square grid is never reachable from here.
            emblemStream = com.nayr.ui.CodeImage
                .stream(Nayr.ContentType.of(intent.getIntExtra("type", 1)), text)
                .getOrElse { return finish() }
        } else {
            frames = runCatching { Nayr.frames(Nayr.encodeSequence(text).buffer) }.getOrElse { return finish() }
        }

        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.attributes = window.attributes.apply { screenBrightness = 1f }

        val full = com.nayr.ui.Screens.FullScreenView(this)
        image = full.image
        caption = full.caption
        val root = full
        root.setOnClickListener { show(index + 1) }
        frame(root)
        show(0)
        if (motionMode) {
            handler.postDelayed(object : Runnable {
                override fun run() {
                    if (isFinishing) return
                    show(index + 1)
                    handler.postDelayed(this, speed)
                }
            }, speed)
        } else if (frames.size > 1) {
            handler.postDelayed(object : Runnable {
                override fun run() {
                    if (isFinishing) return
                    show(index + 1)
                    handler.postDelayed(this, speed)
                }
            }, speed)
        }
    }

    private fun show(i: Int) {
        if (motionMode) {
            val p = player ?: return
            if (p.frameCount == 0) return
            index = ((i % p.frameCount) + p.frameCount) % p.frameCount
            runCatching {
                val width = minOf(resources.displayMetrics.widthPixels, 900)
                image.setImageBitmap(bitmapOf(p.render(index, width)))
                caption.text = "رمز متحرك · الإطار ${index + 1} من ${p.frameCount}"
            }.onFailure { caption.text = "تعذّر العرض: ${it.message}" }
            return
        }
        if (emblemMode) {
            val stream = emblemStream ?: return
            runCatching {
                val width = minOf(resources.displayMetrics.widthPixels, 1024)
                image.setImageBitmap(com.nayr.ui.CodeImage.bitmap(stream, width))
                caption.text = "الكود البصري · ${stream.size} بايت من ${Nayr.opticalCapacity(width)} · v" +
                    packageManager.getPackageInfo(packageName, 0).versionName
            }.onFailure { caption.text = "تعذّر العرض: ${it.message}" }
            return
        }
        if (frames.isEmpty()) return
        index = ((i % frames.size) + frames.size) % frames.size
        val f = frames[index]
        runCatching {
            val width = minOf(resources.displayMetrics.widthPixels, 1024)
            image.setImageBitmap(bitmapOf(Nayr.renderGray(f, width)))
            caption.text = "الإطار ${index + 1} من ${frames.size} · ${f.size} بايت · اضغط للتالي"
        }.onFailure { caption.text = "تعذّر العرض: ${it.message}" }
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }
}
