package com.nayr.ui

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import org.junit.Rule
import org.junit.Test

/** Same screens, a phone that is harder than the Pixel 6: small. */
class ScreenshotSmallTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.NEXUS_5.copy(screenWidth = 320, screenHeight = 640, density = com.android.resources.Density.MEDIUM, fontScale = 1.3f),
        theme = "Theme.NAYR",
        showSystemUi = false,
    )

    private val ctx get() = paparazzi.context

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
            val frame = nayr.sdk.Nayr.encodeText("مرحبًا، هذه رسالة ناير.")
            val gray = nayr.sdk.Nayr.renderGray(frame, 900)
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
                    status = "إطار واحد يحمل 380 بايت · السرعة 700 مللي ثانية",
                    error = null,
                ),
                Screens.CreateActions({}, {}, {}, {}, {}, {}, {}),
                onBack = {},
            ),
        )
    }

    @Test
    fun developer() {
        paparazzi.snapshot(
            Screens.developer(
                ctx,
                Screens.Developer(tab = 0, copied = null),
                Screens.DeveloperActions({}, {}, {}),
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
