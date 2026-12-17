package com.nayr.ui

import android.graphics.Bitmap
import android.graphics.Color
import nayr.sdk.Nayr

/**
 * The one place the app turns text into the optical code picture.
 *
 * Both the create screen and the full-screen display call this, so what the
 * user sees in the preview is byte for byte what another phone's camera sees on
 * the full-screen view. The square grid format is not produced here at all.
 */
object CodeImage {
    /** The size the app draws and reads the mark at. */
    const val SIZE = 1024

    /** Bytes one code carries at [SIZE], straight from the engine. */
    fun capacity(): Int = runCatching { Nayr.opticalCapacity(SIZE) }.getOrDefault(0)

    /**
     * Frame [text] into a code stream, or explain why it does not fit.
     * Never falls back to another format: a payload that does not fit is an
     * error the screen shows, not a different kind of code.
     */
    fun stream(type: Nayr.ContentType, text: String): Result<ByteArray> = runCatching {
        val stream = Nayr.opticalStream(type, null, text.toByteArray(Charsets.UTF_8))
        val cap = Nayr.opticalCapacity(SIZE)
        if (stream.size > cap) {
            throw IllegalArgumentException(
                "النص أطول من سعة الكود البصري: ${stream.size} بايت من $cap. اختصره قليلًا.",
            )
        }
        stream
    }

    /** The mark in its published colours: dark data dots, violet frame. */
    fun bitmap(stream: ByteArray, size: Int = SIZE): Bitmap {
        val img = Nayr.opticalRenderColor(stream, size)
        val px = IntArray(img.width * img.height)
        for (i in px.indices) {
            px[i] = Color.rgb(
                img.rgb[i * 3].toInt() and 0xFF,
                img.rgb[i * 3 + 1].toInt() and 0xFF,
                img.rgb[i * 3 + 2].toInt() and 0xFF,
            )
        }
        return Bitmap.createBitmap(px, img.width, img.height, Bitmap.Config.ARGB_8888)
    }

    /**
     * Read a picture back through the engine. Throws when there is no code.
     *
     * The pixels go to the native reader as RGB and the luminance is computed
     * there, in one place, so the colour maths cannot drift between the screen,
     * the camera and a file picked from the gallery.
     */
    fun read(bitmap: Bitmap): Nayr.Payload {
        val w = bitmap.width
        val h = bitmap.height
        val rgb = ByteArray(w * h * 3)
        val row = IntArray(w)
        for (y in 0 until h) {
            bitmap.getPixels(row, 0, w, 0, y, w, 1)
            for (x in 0 until w) {
                val c = row[x]
                val i = (y * w + x) * 3
                rgb[i] = ((c shr 16) and 0xFF).toByte()
                rgb[i + 1] = ((c shr 8) and 0xFF).toByte()
                rgb[i + 2] = (c and 0xFF).toByte()
            }
        }
        return Nayr.opticalDecodeRgb(rgb, w, h)
    }
}
