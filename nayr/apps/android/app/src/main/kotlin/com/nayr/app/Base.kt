package com.nayr.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ScrollView
import android.widget.Toast
import com.nayr.ui.Ui
import nayr.sdk.Nayr

/** Shared plumbing: RTL host, clipboard, and the engine's pixels to a bitmap. */
abstract class NayrActivity : Activity() {
    /**
     * The app draws text at fixed dp sizes, so the system font scale cannot
     * break a layout. It is still clamped for the few views the platform sizes
     * itself (dialog titles, Toasts, EditText hints).
     */
    override fun attachBaseContext(newBase: android.content.Context) {
        val cfg = android.content.res.Configuration(newBase.resources.configuration)
        cfg.fontScale = cfg.fontScale.coerceIn(1.0f, 1.15f)
        super.attachBaseContext(newBase.createConfigurationContext(cfg))
    }

    protected lateinit var ui: Ui

    override fun setContentView(view: View?) {
        ui = Ui(this)
        window.decorView.layoutDirection = View.LAYOUT_DIRECTION_RTL
        if (view is ScrollView || view is FrameLayout) {
            super.setContentView(view)
        } else {
            super.setContentView(ScrollView(this).apply { addView(view) })
        }
    }

    protected fun frame(view: View) {
        super.setContentView(FrameLayout(this).apply { addView(view) })
    }

    protected fun bitmapOf(gray: Nayr.GrayImage): Bitmap {
        val px = IntArray(gray.width * gray.height)
        for (i in px.indices) {
            val v = gray.pixels[i].toInt() and 0xFF
            px[i] = Color.rgb(v, v, v)
        }
        return Bitmap.createBitmap(px, gray.width, gray.height, Bitmap.Config.ARGB_8888)
    }

    protected fun copy(text: String, label: String) {
        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText(label, text))
        Toast.makeText(this, "تم النسخ", Toast.LENGTH_SHORT).show()
    }

    protected fun share(text: String) {
        val i = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, text)
        }
        startActivity(Intent.createChooser(i, "مشاركة"))
    }

    protected fun open(cls: Class<*>) = startActivity(Intent(this, cls))
}
