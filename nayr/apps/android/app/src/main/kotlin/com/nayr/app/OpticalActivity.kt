package com.nayr.app

import android.content.Intent
import android.content.ContentValues
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import androidx.core.content.FileProvider
import com.nayr.ui.Screens
import nayr.sdk.Nayr
import java.io.File

/**
 * The optical code: text in, one violet mark out, and the mark saved or shared
 * as an image. Everything the screen shows comes from the engine in this build.
 */
class OpticalActivity : NayrActivity() {
    private var text = ""
    private var status = ""
    private var error: String? = null
    private var bitmap: Bitmap? = null
    private var bytes = 0
    private val capacity = runCatching { Nayr.opticalCapacity(1024) }.getOrDefault(0)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        text = intent.getStringExtra("text") ?: "مرحبًا، هذه رسالة ناير."
        rebuild()
    }

    private fun rebuild() {
        bitmap = null
        error = null
        bytes = 0
        status = ""
        if (text.isEmpty()) {
            status = "اكتب شيئًا ليُصدر الكود"
            render()
            return
        }
        try {
            val payload = text.toByteArray(Charsets.UTF_8)
            val stream = Nayr.opticalStream(Nayr.ContentType.TEXT, null, payload)
            bytes = stream.size
            if (stream.size > capacity) {
                error = "النص أطول من سعة الكود: ${stream.size} بايت من $capacity. اختصره أو استخدم «توليد رمز»."
                render()
                return
            }
            val img = Nayr.opticalRenderColor(stream, 1024)
            bitmap = picture(img)
            status = "رمز واحد · ${img.width}×${img.height} بكسل · نقط غامقة وحلقة بنفسجية"
        } catch (e: Throwable) {
            error = "تعذّر توليد الكود: " + (e.message ?: e.javaClass.simpleName)
        }
        render()
    }

    /** The engine hands over the mark already in its published colours. */
    private fun picture(img: Nayr.RgbImage): Bitmap {
        val px = IntArray(img.width * img.height)
        for (i in px.indices) {
            val r = img.rgb[i * 3].toInt() and 0xFF
            val g = img.rgb[i * 3 + 1].toInt() and 0xFF
            val b = img.rgb[i * 3 + 2].toInt() and 0xFF
            px[i] = Color.rgb(r, g, b)
        }
        return Bitmap.createBitmap(px, img.width, img.height, Bitmap.Config.ARGB_8888)
    }

    private fun render() {
        setContentView(
            Screens.optical(
                this,
                Screens.Optical(
                    text = text,
                    bytes = bytes,
                    capacity = capacity,
                    preview = bitmap,
                    status = status,
                    error = error,
                ),
                Screens.OpticalActions(
                    onTextChanged = { text = it; rebuild() },
                    onSave = { save() },
                    onShare = { shareImage() },
                    onRead = {
                        startActivity(Intent(this, ReceiveActivity::class.java).putExtra("pick", true))
                    },
                ),
                onBack = { finish() },
            ),
        )
    }

    private fun pngFile(): File {
        val dir = File(cacheDir, "codes").apply { mkdirs() }
        val file = File(dir, "nayr-code.png")
        file.outputStream().use { bitmap?.compress(Bitmap.CompressFormat.PNG, 100, it) }
        return file
    }

    private fun save() {
        val bmp = bitmap ?: return
        try {
            val name = "nayr-code-${System.currentTimeMillis()}.png"
            val values = ContentValues().apply {
                put(MediaStore.Images.Media.DISPLAY_NAME, name)
                put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/NAYR")
                }
            }
            val uri = contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
            if (uri == null) {
                error = "تعذّر الحفظ: النظام لم يعطِ مكانًا للصورة"
                render()
                return
            }
            contentResolver.openOutputStream(uri)?.use { out ->
                bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            }
            status = "حُفظت الصورة في الصور/NAYR · $name"
            error = null
        } catch (e: Throwable) {
            error = "تعذّر الحفظ: " + (e.message ?: e.javaClass.simpleName)
        }
        render()
    }

    private fun shareImage() {
        if (bitmap == null) return
        try {
            val uri = FileProvider.getUriForFile(this, "$packageName.codes", pngFile())
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "image/png"
                putExtra(Intent.EXTRA_STREAM, uri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            startActivity(Intent.createChooser(send, "مشاركة الكود"))
        } catch (e: Throwable) {
            error = "تعذّرت المشاركة: " + (e.message ?: e.javaClass.simpleName)
            render()
        }
    }
}
