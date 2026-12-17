package com.nayr.app

import android.Manifest
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import com.nayr.ui.Screens
import nayr.sdk.Nayr
import java.util.concurrent.Executors

/** Camera preview, live reassembly, and a result card with copy and share. */
class ReceiveActivity : ComponentActivity() {
    private val executor = Executors.newSingleThreadExecutor()
    private var receiver = Nayr.Receiver()
    private var motion: Nayr.MotionReceiver? = null
    private var motionMode = false
    private var busy = false
    private var done = false
    private var result: String? = null
    private var status = "وجّه الكاميرا نحو شاشة الهاتف الآخر"
    private var failed = 0
    private var cameraError: String? = null
    private var destroyed = false
    private var previewView: PreviewView? = null
    private var pickRequested = false

    /** Built once. After this the screen is only updated, never rebuilt. */
    private var screen: Screens.ReceiveView? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        motionMode = intent.getBooleanExtra("motion", false)
        pickRequested = intent.getBooleanExtra("pick", false)
        if (motionMode) motion = Nayr.MotionReceiver()
        if (motionMode) status = "وجّه الكاميرا نحو الشاشة التي تعرض الرمز المتحرك"

        val actions = Screens.ReceiveActions(
            onReset = {
                motion?.close()
                motion = runCatching { Nayr.MotionReceiver() }.getOrElse { null }
                receiver.close()
                receiver = Nayr.Receiver()
                done = false
                result = null
                failed = 0
                cameraError = null
                status = "وجّه الكاميرا نحو الشاشة الأخرى"
                render()
            },
            onCopy = { result?.let { copy(it, "رسالة ناير") } },
            onShare = { result?.let { share(it) } },
            onRetry = { retryCamera() },
            onPickImage = { pickImage() },
        )
        val view = Screens.ReceiveView(this, actions) { finish() }
        screen = view
        setContentView(view)
        render()

        if (pickRequested) {
            pickImage()
            return
        }
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.CAMERA), 1)
        } else {
            startCamera()
        }
    }

    private fun state(): Screens.Receive {
        if (motionMode) {
            val m = motion
            val (got, expected) = runCatching { m?.progress() ?: (0 to 0) }.getOrElse { 0 to 0 }
            return Screens.Receive(
                cameraError = cameraError,
                status = status,
                progress = if (expected == 0) "في انتظار أول إطار" else "استُلم $got من $expected إطارًا",
                received = got,
                total = expected,
                result = result,
                failedPhotos = failed,
            )
        }
        val p = runCatching { receiver.progress() }.getOrNull()
        val progress = if (p == null || p.total == 0) "" else
            if (p.missing.isEmpty()) "كل الإطارات وصلت" else "ناقص: ${p.missing.joinToString("، ")}"
        return Screens.Receive(
            cameraError = cameraError,
            status = status,
            progress = progress,
            received = p?.received ?: 0,
            total = p?.total ?: 0,
            result = result,
            failedPhotos = failed,
        )
    }

    /**
     * Push the current state into the one screen. Always on the main thread, and
     * a failure here shows a message inside the screen instead of closing the
     * app through the global crash handler.
     */
    private fun render() {
        if (destroyed) return
        val v = screen ?: return
        runOnUiThread {
            if (destroyed) return@runOnUiThread
            try {
                v.update(state())
            } catch (e: Throwable) {
                v.showBanner("تعذر تحديث الشاشة: " + reasonFor(e))
            }
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) {
            startCamera()
        } else {
            cameraError = "إذن الكاميرا غير ممنوح. امنحه من إعدادات التطبيق ثم أعد المحاولة."
            render()
        }
    }

    /** Read a code from an image already on the device, not from the camera. */
    private fun pickImage() {
        try {
            startActivityForResult(
                android.content.Intent(android.content.Intent.ACTION_GET_CONTENT).apply { type = "image/*" },
                PICK_REQUEST,
            )
        } catch (e: Throwable) {
            cameraError = "تعذّر فتح صور الجهاز: " + reasonFor(e)
            render()
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: android.content.Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != PICK_REQUEST) return
        val uri = data?.data
        if (resultCode != RESULT_OK || uri == null) {
            cameraError = "لم تُختر صورة. اختر صورة كود محفوظة أو استخدم الكاميرا."
            render()
            return
        }
        try {
            // Copy the picked image to a private file first: a content stream can
            // only be read once, and BitmapFactory needs to read it twice for
            // some providers.
            val tmp = java.io.File(cacheDir, "picked.png")
            contentResolver.openInputStream(uri)?.use { input ->
                tmp.outputStream().use { out -> input.copyTo(out) }
            } ?: throw IllegalStateException("تعذّر فتح الملف المختار")
            val bitmap = android.graphics.BitmapFactory.decodeFile(tmp.absolutePath)
                ?: throw IllegalStateException("الصورة غير قابلة للقراءة (${tmp.length()} بايت)")
            val w = bitmap.width
            val h = bitmap.height
            val px = ByteArray(w * h)
            val row = IntArray(w)
            for (y in 0 until h) {
                bitmap.getPixels(row, 0, w, 0, y, w, 1)
                for (x in 0 until w) {
                    val c = row[x]
                    val r = (c shr 16) and 0xFF
                    val g = (c shr 8) and 0xFF
                    val b = c and 0xFF
                    // Luminance, so dark dots and violet ink both read as ink.
                    px[y * w + x] = ((r * 299 + g * 587 + b * 114) / 1000).toByte()
                }
            }
            val payload = runCatching { com.nayr.ui.CodeImage.read(bitmap) }.getOrNull()
            cameraError = null
            if (payload == null) {
                result = null
                status = "لم أجد كودًا بصريًا في هذه الصورة. تأكد أن الكود كامل وعلى خلفية فاتحة."
                failed++
            } else {
                result = payload.asText() ?: ("محتوى ثنائي · ${payload.data.size} بايت")
                status = "قُرئ من صورة · ${payload.type.name}"
                done = true
            }
        } catch (e: Throwable) {
            cameraError = "تعذّرت قراءة الصورة: " + reasonFor(e)
        }
        render()
    }

    private fun retryCamera() {
        cameraError = null
        previewView = null
        render()
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.CAMERA), 1)
        } else {
            startCamera()
        }
    }

    private fun startCamera() {
        if (destroyed) return
        try {
            bindCamera()
        } catch (e: Throwable) {
            cameraError = reasonFor(e)
            render()
        }
    }

    private fun reasonFor(e: Throwable): String {
        val cls = e.javaClass.simpleName
        val msg = e.message?.take(120) ?: ""
        return if (msg.isEmpty()) cls else "$cls: $msg"
    }

    private fun bindCamera() {
        val pv = PreviewView(this).apply {
            implementationMode = PreviewView.ImplementationMode.COMPATIBLE
            scaleType = PreviewView.ScaleType.FILL_CENTER
        }
        previewView = pv
        // Added once, by the screen, which detaches it from any old parent first.
        runCatching { screen?.setPreview(pv) }.onFailure {
            cameraError = "تعذّر عرض الكاميرا: " + reasonFor(it)
        }
        render()
        val future = ProcessCameraProvider.getInstance(this)
        future.addListener({
            if (destroyed) return@addListener
            try {
                val provider = future.get()
                val preview = Preview.Builder().build().also { it.setSurfaceProvider(pv.surfaceProvider) }
                val analysis = ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .build()
                analysis.setAnalyzer(executor) { image -> analyze(image) }
                provider.unbindAll()
                provider.bindToLifecycle(this, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis)
            } catch (e: Throwable) {
                cameraError = "تعذّر تشغيل الكاميرا: " + reasonFor(e)
                render()
            }
        }, ContextCompat.getMainExecutor(this))
    }

    private fun analyze(image: ImageProxy) {
        if (done || busy) {
            image.close()
            return
        }
        busy = true
        try {
            val w = image.width
            val h = image.height
            if (w <= 0 || h <= 0 || image.planes.isEmpty()) {
                failed++
                return
            }
            val plane = image.planes[0]
            val buffer = plane.buffer
            val rowStride = plane.rowStride
            val pixels = ByteArray(w * h)
            if (rowStride == w) {
                buffer.get(pixels)
            } else {
                for (y in 0 until h) {
                    buffer.position(y * rowStride)
                    buffer.get(pixels, y * w, w)
                }
            }
            if (motionMode) {
                val m = motion ?: return
                val complete = try {
                    m.accept(pixels, w, h)
                } catch (e: Throwable) {
                    cameraError = "تعذّرت قراءة الإطار: " + reasonFor(e)
                    done = true
                    render()
                    return
                }
                if (complete) {
                    val p = m.finish()
                    result = p.asText() ?: ("محتوى ثنائي · ${p.data.size} بايت")
                    done = true
                    status = "استُلم: " + p.type.name + (p.label?.let { " · " + it } ?: "")
                }
                render()
                return
            }
            val payload = runCatching { Nayr.opticalDecode(pixels, w, h) }.getOrNull()
            if (payload != null) {
                result = payload.asText() ?: ("محتوى ثنائي · ${payload.data.size} بايت")
                done = true
                status = "قُرئ من الكاميرا · ${payload.type.name}"
                render()
                return
            }
            val frame = Nayr.decodeGray(pixels, w, h)
            when (receiver.accept(frame)) {
                Nayr.Outcome.COMPLETE -> {
                    result = receiver.finish()
                    done = true
                    status = "اكتملت الرسالة"
                }
                Nayr.Outcome.REJECTED, Nayr.Outcome.FOREIGN -> failed++
                else -> {}
            }
            render()
        } catch (e: Throwable) {
            // A bad frame must never take the app down.
            runOnUiThread { screen?.showBanner("تعذر التحليل، جرّب تاني: " + reasonFor(e)) }
        } finally {
            busy = false
            image.close()
        }
    }

    override fun onDestroy() {
        destroyed = true
        runCatching { receiver.close() }
        runCatching { motion?.close() }
        executor.shutdown()
        super.onDestroy()
    }

    private fun copy(text: String, label: String) {
        val cm = getSystemService(android.content.Context.CLIPBOARD_SERVICE)
            as android.content.ClipboardManager
        cm.setPrimaryClip(android.content.ClipData.newPlainText(label, text))
        android.widget.Toast.makeText(this, "تم النسخ", android.widget.Toast.LENGTH_SHORT).show()
    }

    private fun share(text: String) {
        val i = android.content.Intent(android.content.Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(android.content.Intent.EXTRA_TEXT, text)
        }
        startActivity(android.content.Intent.createChooser(i, "مشاركة"))
    }

    private companion object {
        const val PICK_REQUEST = 7
    }
}
