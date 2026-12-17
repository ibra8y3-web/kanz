package com.nayr.ui

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import org.junit.Rule
import org.junit.Test

/**
 * Renders every screen with the same code the phone runs, and writes a PNG for
 * each one. This is how the screens are reviewed without a device.
 */
class ScreenshotTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_6.copy(screenHeight = 2600),
        theme = "Theme.NAYR",
        showSystemUi = false,
    )

    private val ctx get() = paparazzi.context

    init {
        Version.label = "v2.0.7"
    }

    @Test
    fun home() {
        paparazzi.snapshot(
            Screens.home(
                ctx,
                Screens.Home(
                    fingerprint = "3F9A-71C4-8B2E-05D6",
                    engineCount = 13,
                    version = "NAYR/1",
                    maxTextBytes = 380,
                    selftest = "الاختبار الذاتي: نجح (10 فحوص)",
                    ready = true,
                ),
                Screens.HomeActions({}, {}, {}, {}, {}, {}, {}, {}, {}),
            ),
        )
    }

    @Test
    fun create() {
        val preview = run {
            val stream = nayr.sdk.Nayr.emblemStream(
                nayr.sdk.Nayr.ContentType.TEXT, null, "مرحبًا، هذه رسالة ناير.".toByteArray(),
            )
            val gray = nayr.sdk.Nayr.emblemRender(stream, 640)
            val px = IntArray(gray.width * gray.height)
            for (i in px.indices) {
                val v = gray.pixels[i].toInt() and 0xFF
                px[i] = android.graphics.Color.rgb(v, v, v)
            }
            android.graphics.Bitmap.createBitmap(px, gray.width, gray.height, android.graphics.Bitmap.Config.ARGB_8888)
        }
        paparazzi.snapshot(
            Screens.create(
                ctx,
                Screens.Create(
                    text = "مرحبًا، هذه رسالة ناير.",
                    frames = 1,
                    bytes = 129,
                    preview = preview,
                    playing = true,
                    speedMs = 700,
                    status = "شعار دائري واحد يحمل حتى 104 بايت",
                    error = null,
                    emblem = true,
                ),
                Screens.CreateActions({}, {}, {}, {}, {}, {}, {}),
                onBack = {},
            ),
        )
    }

    /** The optical code the app draws: engine output, tinted the way the app tints it. */
    private fun opticalBitmap(size: Int, text: String): Pair<android.graphics.Bitmap, ByteArray> {
        val stream = nayr.sdk.Nayr.opticalStream(nayr.sdk.Nayr.ContentType.TEXT, null, text.toByteArray())
        val img = nayr.sdk.Nayr.opticalRenderColor(stream, size)
        val px = IntArray(img.width * img.height)
        for (i in px.indices) {
            px[i] = android.graphics.Color.rgb(
                img.rgb[i * 3].toInt() and 0xFF,
                img.rgb[i * 3 + 1].toInt() and 0xFF,
                img.rgb[i * 3 + 2].toInt() and 0xFF,
            )
        }
        // The luminance the reader would see, kept beside the picture: reading it
        // back out of the Bitmap depends on the graphics implementation, and the
        // engine is what is being tested here.
        val lum = ByteArray(px.size)
        for (i in px.indices) {
            val c = px[i]
            val r = android.graphics.Color.red(c)
            val g = android.graphics.Color.green(c)
            val b = android.graphics.Color.blue(c)
            lum[i] = ((r * 299 + g * 587 + b * 114) / 1000).toByte()
        }
        return android.graphics.Bitmap.createBitmap(px, img.width, img.height, android.graphics.Bitmap.Config.ARGB_8888) to lum
    }

    @Test
    fun optical() {
        val text = "مرحبًا، هذه رسالة ناير."
        val stream = nayr.sdk.Nayr.opticalStream(nayr.sdk.Nayr.ContentType.TEXT, null, text.toByteArray())
        paparazzi.snapshot(
            Screens.optical(
                ctx,
                Screens.Optical(
                    text = text,
                    bytes = stream.size,
                    capacity = nayr.sdk.Nayr.opticalCapacity(1024),
                    preview = opticalBitmap(1024, text).first,
                    status = "رمز واحد · 1024×1024 بكسل · نقط غامقة وحلقة بنفسجية",
                    error = null,
                ),
                Screens.OpticalActions({}, {}, {}, {}),
                onBack = {},
            ),
        )
    }

    /**
     * The round trip the user actually performs: the app's own picture, decoded
     * by the app's own reader, through the same CodeImage helpers the create and
     * full-screen screens use.
     */
    @Test
    fun appCodeDecodesBack() {
        val text = "مرحبًا، هذه رسالة ناير."
        val stream = CodeImage.stream(nayr.sdk.Nayr.ContentType.TEXT, text).getOrThrow()
        // The picture the screens show, turned into the exact RGB the reader
        // takes. Reading it back out of a Bitmap needs a real graphics stack,
        // which this renderer stubs out, so the RGB is built from the same
        // engine bytes the picture is made of.
        val img = nayr.sdk.Nayr.opticalRenderColor(stream, 1024)
        check(CodeImage.bitmap(stream, 1024).width == 1024) { "the picture is 1024 wide" }
        val payload = nayr.sdk.Nayr.opticalDecodeRgb(img.rgb, img.width, img.height)
        check(payload.data.contentEquals(text.toByteArray())) {
            "the app's own code did not read back: ${String(payload.data)}"
        }
        paparazzi.snapshot(
            Screens.receive(
                ctx,
                Screens.Receive(
                    status = "قُرئ من صورة · ${payload.type.name}",
                    progress = "",
                    received = 0,
                    total = 0,
                    result = payload.asText(),
                    failedPhotos = 0,
                ),
                Screens.ReceiveActions({}, {}, {}, {}),
                onBack = {},
            ),
        )
    }

    /** Full screen shows the same circular mark, in the same colours. */
    @Test
    fun fullScreenEmblem() {
        val text = "مرحبًا، هذه رسالة ناير."
        val stream = CodeImage.stream(nayr.sdk.Nayr.ContentType.TEXT, text).getOrThrow()
        val picture = CodeImage.bitmap(stream, 1024)
        paparazzi.snapshot(
            Screens.fullScreen(
                ctx,
                Screens.FullScreen(
                    picture = picture,
                    caption = "الكود البصري · ${stream.size} بايت من ${CodeImage.capacity()} · v2.0.8",
                ),
                onBack = {},
            ),
        )
    }

    @Test
    fun errorCard() {
        // A real failure from the receive path: finishing a motion reader that
        // has no frames yet throws in the native layer.
        val real = runCatching { nayr.sdk.Nayr.MotionReceiver().finish() }.exceptionOrNull()
            ?: error("expected the motion reader to refuse an empty stream")
        val (kind, message, frames) = CrashText.describe(real)
        paparazzi.snapshot(
            Screens.error(
                ctx,
                Screens.Error(kind = kind, message = message, frames = frames),
                Screens.ErrorActions({}, {}, {}),
            ),
        )
    }

    @Test
    fun receive() {
        paparazzi.snapshot(
            Screens.receive(
                ctx,
                Screens.Receive(
                    status = "جارٍ التجميع",
                    progress = "ناقص: 1، 3",
                    received = 2,
                    total = 4,
                    result = null,
                    failedPhotos = 0,
                ),
                Screens.ReceiveActions({}, {}, {}, {}),
                onBack = {},
            ),
        )
    }

    @Test
    fun session() {
        paparazzi.snapshot(
            Screens.session(
                ctx,
                Screens.Session(
                    fingerprint = "3F9A-71C4-8B2E-05D6",
                    peerFingerprint = "A2D1-90FF-43C8-7E11",
                    state = "جلسة مفتوحة",
                    report = "session=25691a51704d5dfd peer=2429-2068-16BB-621E aead=true replay_refused=true ack=true",
                    encrypted = true,
                ),
                Screens.SessionActions({}, {}, {}),
                onBack = {},
            ),
        )
    }

    @Test
    fun history() {
        paparazzi.snapshot(
            Screens.history(
                ctx,
                listOf(
                    Screens.HistoryItem("16 ديسمبر · 11:20 م", true, 3, "مرحبًا، هذه رسالة ناير. نص أطول ليُقسَّم إلى أكثر من إطار."),
                    Screens.HistoryItem("16 ديسمبر · 10:04 م", false, 1, "رسالة مستلمة من الهاتف الآخر عبر الكاميرا."),
                ),
                onOpen = {},
                onBack = {},
            ),
        )
    }

    @Test
    fun historyEmpty() {
        paparazzi.snapshot(Screens.history(ctx, emptyList(), {}, {}))
    }

    @Test
    fun settings() {
        paparazzi.snapshot(
            Screens.settings(
                ctx,
                Screens.Settings(
                    version = "NAYR/1",
                    abi = 1,
                    maxTextBytes = 380,
                    engines = listOf(
                        "core", "data", "wire", "recovery", "profiles", "geometry", "render",
                        "vision", "decoder", "temporal", "security", "sdk", "ffi",
                    ),
                    selftest = "نجح: 10 فحوص في 84 مللي ثانية",
                    dark = false,
                ),
                Screens.SettingsActions({}, {}),
                onBack = {},
            ),
        )
    }
}
