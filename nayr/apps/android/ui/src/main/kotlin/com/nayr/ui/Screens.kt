package com.nayr.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.view.Gravity
import android.view.View
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

/**
 * Every screen of the app, built from the design system. The activities only
 * feed state in and wire callbacks out, which is what lets the screenshot tests
 * render exactly what a phone shows.
 */
object Screens {

    // ---- home ------------------------------------------------------------

    data class Home(
        val fingerprint: String,
        val engineCount: Int,
        val version: String,
        val maxTextBytes: Int,
        val selftest: String,
        val ready: Boolean,
    )

    class HomeActions(
        val onCreate: () -> Unit,
        val onReceive: () -> Unit,
        val onMotionReceive: () -> Unit = {},
        val onOptical: () -> Unit = {},
        val onDeveloper: () -> Unit = {},
        val onSession: () -> Unit,
        val onHistory: () -> Unit,
        val onSettings: () -> Unit,
        val onCopyFingerprint: () -> Unit,
    )

    fun home(ctx: Context, s: Home, a: HomeActions): View {
        val ui = Ui(ctx)
        val c = Components(ui)
        val root = c.screen("ناير", "صيغة رموز لأي تطبيق")

        val status = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, 0, 0, ui.dp(Dimens.M))
            addView(c.pill(if (s.ready) "المحركات جاهزة" else "المحركات غير محمّلة", if (s.ready) ui.pal.ok else ui.pal.danger))
            addView(
                ui.text("${s.engineCount} محركًا", ui.sp(12f), ui.type.regular(12f).second, ui.pal.textFaint).apply {
                    setPadding(0, 0, ui.dp(Dimens.S), 0)
                },
            )
        }
        root.addView(status)

        val hero = ui.card(1).apply {
            addView(
                ui.text(
                    "ناير صيغة مستقلة لتمثيل البيانات في رمز بصري. التطبيق يولّد رمزًا بدالة واحدة ويقرأه بدالة واحدة. هذا التطبيق أداة مرجعية للصيغة: يولّد رموزًا ويقرأها.",
                    ui.sp(13f), ui.type.regular(13f).second, ui.pal.text,
                ).apply { setPadding(0, 0, 0, ui.dp(Dimens.M)) },
            )
            addView(c.valueChip("بصمة هذا الجهاز", s.fingerprint, "نسخ", a.onCopyFingerprint))
        }
        root.addView(hero)

        root.addView(
            c.actionCard(R.drawable.ic_session, "قسم المطوّر", "الصيغة، والدالتان، وأنواع المحتوى، والحدود، وأمثلة كود") { a.onDeveloper() },
        )

        root.addView(
            c.actionCard(R.drawable.ic_create, "الكود البصري", "حلقات بنفسجية على خلفية بيضاء، حتى 104 بايت") { a.onOptical() },
        )
        root.addView(
            c.actionCard(R.drawable.ic_create, "توليد رمز", "رمز ثابت واحد يحمل حتى 380 بايت") { a.onCreate() },
        )
        root.addView(
            c.actionCard(R.drawable.ic_receive, "قراءة رمز", "الكاميرا تقرأ الرمز وتعيد البايتات ونوعها") { a.onReceive() },
        )

        root.addView(
            c.actionCard(R.drawable.ic_session, "قراءة تتابع", "تسلسل إطارات متحركة يحمل رسالة أطول") { a.onMotionReceive() },
        )

        root.addView(c.sectionTitle("المزيد"))
        root.addView(c.listRow(R.drawable.ic_history, "السجل", "الرموز التي وُلّدت وقُرئت على هذا الجهاز") { a.onHistory() })
        root.addView(c.listRow(R.drawable.ic_settings, "الإعدادات", "المحركات والاختبار الذاتي والنسخة") { a.onSettings() })

        root.addView(
            ui.text("النسخة ${s.version}", ui.sp(11f), ui.type.regular(11f).second, ui.pal.textFaint, Gravity.CENTER).apply {
                setPadding(0, ui.dp(Dimens.XL), 0, 0)
            },
        )
        return root
    }

    // ---- create ----------------------------------------------------------

    data class Create(
        val text: String,
        val contentType: nayr.sdk.Nayr.ContentType = nayr.sdk.Nayr.ContentType.TEXT,
        val frames: Int,
        val bytes: Int,
        val preview: Bitmap?,
        val playing: Boolean,
        val speedMs: Int,
        val status: String,
        val error: String?,
        val emblem: Boolean = false,
    )

    class CreateActions(
        val onTextChanged: (String) -> Unit,
        val onType: (nayr.sdk.Nayr.ContentType) -> Unit = {},
        val onMotion: () -> Unit = {},
        val onTogglePlay: () -> Unit,
        val onSpeed: (Int) -> Unit,
        val onSave: () -> Unit,
        val onFullScreen: () -> Unit,
    )

    fun create(ctx: Context, s: Create, a: CreateActions, onBack: () -> Unit): View {
        val ui = Ui(ctx)
        val c = Components(ui)
        val root = c.screen("إنشاء رسالة", null, onBack)

        root.addView(
            android.widget.HorizontalScrollView(ctx).apply {
                isHorizontalScrollBarEnabled = false
                layoutDirection = View.LAYOUT_DIRECTION_RTL
                setPadding(0, 0, 0, ui.dp(Dimens.S))
                addView(
            LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                layoutDirection = View.LAYOUT_DIRECTION_RTL
                gravity = Gravity.CENTER_VERTICAL
                val types = listOf(
                    nayr.sdk.Nayr.ContentType.TEXT to "نص",
                    nayr.sdk.Nayr.ContentType.URI to "رابط",
                    nayr.sdk.Nayr.ContentType.VCARD to "بطاقة",
                    nayr.sdk.Nayr.ContentType.FILE to "ملف",
                )
                for ((type, label) in types) {
                    val selected = s.contentType == type
                    addView(
                        ui.text(label, ui.sp(12.5f), ui.type.bodyMedium(12.5f).second, if (selected) ui.pal.onAccent else ui.pal.textDim, Gravity.CENTER).apply {
                            isSingleLine = true
                            background = ui.rounded(if (selected) ui.pal.accent else ui.pal.surfaceAlt, 100f)
                            setPadding(ui.dp(Dimens.M), ui.dp(Dimens.S), ui.dp(Dimens.M), ui.dp(Dimens.S))
                            val lp = LinearLayout.LayoutParams(
                                LinearLayout.LayoutParams.WRAP_CONTENT,
                                LinearLayout.LayoutParams.WRAP_CONTENT,
                            )
                            lp.setMargins(0, 0, ui.dp(Dimens.XS), 0)
                            layoutParams = lp
                            setOnClickListener { a.onType(type) }
                        },
                    )
                }
            },
                )
            },
        )

        val input = ui.card().apply {
            addView(ui.text("النص", ui.sp(13f), ui.type.bodyMedium(13f).second, ui.pal.textDim))
            addView(
                EditText(ctx).apply {
                    setText(s.text)
                    hint = "اكتب النص هنا…"
                    setTextColor(ui.pal.text)
                    setHintTextColor(ui.pal.textFaint)
                    setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.sp(16f))
                    typeface = ui.type.regular(16f).second
                    setBackgroundColor(0)
                    minLines = 3
                    gravity = Gravity.START or Gravity.TOP
                    layoutDirection = View.LAYOUT_DIRECTION_RTL
                    addTextChangedListener(object : android.text.TextWatcher {
                        override fun afterTextChanged(e: android.text.Editable?) = a.onTextChanged(e?.toString() ?: "")
                        override fun beforeTextChanged(t: CharSequence?, st: Int, cn: Int, af: Int) {}
                        override fun onTextChanged(t: CharSequence?, st: Int, b: Int, cn: Int) {}
                    })
                },
            )
        }
        root.addView(input)

        root.addView(
            LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                layoutDirection = View.LAYOUT_DIRECTION_RTL
                setPadding(0, ui.dp(Dimens.S), 0, 0)
                addView(c.pill("${s.frames} إطارًا", ui.pal.accent))
                addView(LinearLayout(ctx).apply { setPadding(ui.dp(Dimens.S), 0, 0, 0); addView(c.pill("${s.bytes} بايت", ui.pal.textDim)) })
            },
        )

        val preview = c.preview(ImageView(ctx))
        preview.setImageBitmap(s.preview)
        root.addView(preview)

        if (s.error != null) {
            root.addView(
                ui.text(s.error, ui.sp(13f), ui.type.regular(13f).second, ui.pal.danger).apply {
                    setPadding(0, 0, 0, ui.dp(Dimens.S))
                },
            )
        } else {
            root.addView(
                ui.text(s.status, ui.sp(12f), ui.type.regular(12f).second, ui.pal.textDim).apply {
                    setPadding(0, 0, 0, ui.dp(Dimens.S))
                },
            )
        }

        root.addView(
            LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                layoutDirection = View.LAYOUT_DIRECTION_RTL
                gravity = Gravity.CENTER_VERTICAL
                background = ui.rounded(ui.pal.surfaceAlt, 18f)
                setPadding(ui.dp(Dimens.S), ui.dp(Dimens.XS), ui.dp(Dimens.S), ui.dp(Dimens.XS))
                addView(
                    LinearLayout(ctx).apply {
                        orientation = LinearLayout.VERTICAL
                        gravity = Gravity.CENTER
                        background = ui.rounded(ui.pal.accent, 100f)
                        layoutParams = LinearLayout.LayoutParams(ui.dp(32), ui.dp(32))
                        setOnClickListener { a.onTogglePlay() }
                        addView(ui.icon(if (s.playing) R.drawable.ic_pause else R.drawable.ic_play, 14, ui.pal.onAccent))
                    },
                )
                addView(
                    LinearLayout(ctx).apply {
                        layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
                    },
                )
                for ((label, ms) in listOf("بطيء" to 1200, "عادي" to 700, "سريع" to 350)) {
                    val selected = s.speedMs == ms
                    addView(
                        ui.text(label, ui.sp(12.5f), ui.type.bodyMedium(12.5f).second, if (selected) ui.pal.onAccent else ui.pal.textDim, Gravity.CENTER).apply {
                            background = ui.rounded(if (selected) ui.pal.accent else 0x00000000, 100f)
                            setPadding(ui.dp(Dimens.S + 2), ui.dp(Dimens.XS + 2), ui.dp(Dimens.S + 2), ui.dp(Dimens.XS + 2))
                            setOnClickListener { a.onSpeed(ms) }
                        },
                    )
                }
            },
        )

        if (s.emblem) {
            root.addView(
                ui.text(
                    "شعار دائري · NAYR-EMBLEM-1 · حتى ${nayr.sdk.Nayr.emblemCapacity(1024)} بايت",
                    ui.sp(12f), ui.type.regular(12f).second, ui.pal.textDim, Gravity.CENTER,
                ).apply { setPadding(0, ui.dp(Dimens.S), 0, 0) },
            )
        }
        root.addView(c.primaryButton("عرض بملء الشاشة") { a.onFullScreen() })
        root.addView(c.secondaryButton("عرض كرمز متحرك") { a.onMotion() })
        root.addView(c.secondaryButton("حفظ في السجل") { a.onSave() })
        return root
    }

    // ---- optical code ----------------------------------------------------

    data class Optical(
        val text: String,
        val bytes: Int,
        val capacity: Int,
        val preview: Bitmap?,
        val status: String,
        val error: String?,
    )

    class OpticalActions(
        val onTextChanged: (String) -> Unit,
        val onSave: () -> Unit,
        val onShare: () -> Unit,
        val onRead: () -> Unit,
    )

    /**
     * The optical code: one violet mark on white. What the user types is what the
     * mark carries, so the count under the field is the real byte count of the
     * payload the engine framed, not an estimate.
     */
    fun optical(ctx: Context, s: Optical, a: OpticalActions, onBack: () -> Unit): View {
        val ui = Ui(ctx)
        val c = Components(ui)
        val root = c.screen("الكود البصري", "حلقات بنفسجية على خلفية بيضاء", onBack)

        root.addView(
            ui.card().apply {
                addView(ui.text("النص أو البيانات", ui.sp(13f), ui.type.bodyMedium(13f).second, ui.pal.textDim))
                addView(
                    EditText(ctx).apply {
                        setText(s.text)
                        hint = "اكتب نصًا أو الصق بيانات…"
                        setTextColor(ui.pal.text)
                        setHintTextColor(ui.pal.textFaint)
                        setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.sp(16f))
                        typeface = ui.type.regular(16f).second
                        setBackgroundColor(0)
                        minLines = 3
                        gravity = Gravity.START or Gravity.TOP
                        layoutDirection = View.LAYOUT_DIRECTION_RTL
                        addTextChangedListener(object : android.text.TextWatcher {
                            override fun afterTextChanged(e: android.text.Editable?) =
                                a.onTextChanged(e?.toString() ?: "")
                            override fun beforeTextChanged(t: CharSequence?, st: Int, cn: Int, af: Int) {}
                            override fun onTextChanged(t: CharSequence?, st: Int, b: Int, cn: Int) {}
                        })
                    },
                )
            },
        )

        root.addView(
            LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                layoutDirection = View.LAYOUT_DIRECTION_RTL
                setPadding(0, ui.dp(Dimens.S), 0, 0)
                addView(c.pill("${s.bytes} بايت", ui.pal.accent))
                addView(
                    LinearLayout(ctx).apply {
                        setPadding(ui.dp(Dimens.S), 0, 0, 0)
                        addView(c.pill("من ${s.capacity}", ui.pal.textDim))
                    },
                )
            },
        )

        // The mark sits on white, at 1:1 with the 1024 px image the engine drew.
        root.addView(
            LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                setBackgroundColor(0xFFFFFFFF.toInt())
                setPadding(ui.dp(16), ui.dp(16), ui.dp(16), ui.dp(16))
                layoutParams = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = ui.dp(Dimens.M) }
                addView(
                    ImageView(ctx).apply {
                        setImageBitmap(s.preview)
                        adjustViewBounds = true
                        scaleType = ImageView.ScaleType.FIT_CENTER
                        layoutParams = LinearLayout.LayoutParams(
                            LinearLayout.LayoutParams.MATCH_PARENT,
                            ui.dp(300),
                        )
                    },
                )
            },
        )

        if (s.error != null) {
            root.addView(
                ui.text(s.error, ui.sp(13f), ui.type.regular(13f).second, ui.pal.danger).apply {
                    setPadding(0, ui.dp(Dimens.M), 0, ui.dp(Dimens.S))
                },
            )
        } else {
            root.addView(
                ui.text(s.status, ui.sp(12f), ui.type.regular(12f).second, ui.pal.textDim).apply {
                    setPadding(0, ui.dp(Dimens.M), 0, ui.dp(Dimens.S))
                },
            )
        }

        root.addView(c.primaryButton("حفظ الصورة") { a.onSave() })
        root.addView(c.secondaryButton("مشاركة الصورة") { a.onShare() })
        root.addView(c.secondaryButton("قراءة رمز من صورة") { a.onRead() })
        return root
    }

    // ---- receive ---------------------------------------------------------

    data class Receive(
        val cameraError: String? = null,
        val status: String,
        val progress: String,
        val received: Int,
        val total: Int,
        val result: String?,
        val failedPhotos: Int,
    )

    class ReceiveActions(
        val onReset: () -> Unit,
        val onCopy: () -> Unit,
        val onShare: () -> Unit,
        val onRetry: () -> Unit = {},
        val onPickImage: () -> Unit = {},
    )

    /** Four corner brackets and a centre diamond: where to put the other screen. */
    class FrameGuide(ctx: Context) : View(ctx) {
        private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            color = 0xFFFFFFFF.toInt()
            strokeWidth = 6f
            strokeCap = Paint.Cap.ROUND
        }
        private val path = Path()

        override fun onDraw(canvas: Canvas) {
            val w = width.toFloat()
            val h = height.toFloat()
            val box = minOf(w, h) * 0.72f
            val left = (w - box) / 2f
            val top = (h - box) / 2f
            val right = left + box
            val bottom = top + box
            val arm = box * 0.16f
            path.reset()
            path.moveTo(left, top + arm); path.lineTo(left, top); path.lineTo(left + arm, top)
            path.moveTo(right - arm, top); path.lineTo(right, top); path.lineTo(right, top + arm)
            path.moveTo(right, bottom - arm); path.lineTo(right, bottom); path.lineTo(right - arm, bottom)
            path.moveTo(left + arm, bottom); path.lineTo(left, bottom); path.lineTo(left, bottom - arm)
            canvas.drawPath(path, stroke)
            val cx = w / 2f
            val cy = h / 2f
            val d = box * 0.18f
            path.reset()
            path.moveTo(cx, cy - d); path.lineTo(cx + d, cy); path.lineTo(cx, cy + d); path.lineTo(cx - d, cy)
            path.close()
            stroke.alpha = 140
            canvas.drawPath(path, stroke)
        }
    }

    /**
     * The receive screen, built once and then updated.
     *
     * The camera hands us a frame every few milliseconds. Rebuilding the screen
     * for each one is what used to re-attach the preview view to a new parent and
     * crash with "The specified child already has a parent" on a real phone, so
     * this view is constructed a single time in onCreate and `update` only
     * changes text, colour and visibility. Nothing here adds a child after the
     * constructor, except the preview, which is added once and detached from any
     * previous parent first.
     */
    class ReceiveView(
        ctx: Context,
        private val a: ReceiveActions,
        onBack: () -> Unit,
    ) : LinearLayout(ctx) {
        private val ui = Ui(ctx)
        private val c = Components(ui)
        private val stage: FrameLayout
        private val pill: TextView
        private val statusText: TextView
        private val progressText: TextView
        private val resultCard: LinearLayout
        private val resultText: TextView
        private val banner: TextView
        private val cameraCard: LinearLayout
        private val cameraErrorText: TextView
        private var preview: View? = null

        init {
            orientation = VERTICAL
            setBackgroundColor(ui.pal.bg)
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            setPadding(ui.dp(Dimens.L), ui.dp(Dimens.XL), ui.dp(Dimens.L), ui.dp(Dimens.L))
            addView(c.header("استقبال", onBack))

            cameraCard = ui.card().apply {
                addView(ui.text("الكاميرا مش متاحة", ui.sp(17f), ui.type.title(17f).second, ui.pal.text))
                cameraErrorText = ui.text("", ui.sp(13f), ui.type.regular(13f).second, ui.pal.textDim).apply {
                    setPadding(0, ui.dp(Dimens.S), 0, 0)
                }
                addView(cameraErrorText)
                addView(c.secondaryButton("إعادة المحاولة") { a.onRetry() })
            }
            cameraCard.visibility = GONE
            addView(cameraCard)

            stage = FrameLayout(ctx).apply {
                layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, ui.dp(320))
                background = ui.rounded(0xFF0B0B10.toInt(), 24f)
                clipToOutline = true
            }
            stage.addView(
                ui.text("الكاميرا هنا", ui.sp(13f), ui.type.regular(13f).second, 0x66FFFFFF, Gravity.CENTER),
                FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT),
            )
            stage.addView(
                FrameGuide(ctx),
                FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT),
            )
            addView(stage)

            val state = LinearLayout(ctx).apply {
                orientation = VERTICAL
                background = ui.rounded(ui.pal.surface, 20f, ui.pal.outline, 1)
                setPadding(ui.dp(Dimens.L), ui.dp(Dimens.M), ui.dp(Dimens.L), ui.dp(Dimens.M))
                layoutParams = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = ui.dp(Dimens.M) }
            }
            pill = ui.text("في الانتظار", ui.sp(12.5f), ui.type.bodyMedium(12.5f).second, ui.pal.textDim, Gravity.CENTER).apply {
                background = ui.rounded(ui.pal.accentSoft, 100f)
                setPadding(ui.dp(Dimens.S), ui.dp(2), ui.dp(Dimens.S), ui.dp(2))
            }
            statusText = ui.text("", ui.sp(13f), ui.type.regular(13f).second, ui.pal.textDim).apply {
                setPadding(0, 0, ui.dp(Dimens.S), 0)
            }
            progressText = ui.text("", ui.sp(12f), ui.type.regular(12f).second, ui.pal.textFaint).apply {
                setPadding(0, ui.dp(Dimens.XS), 0, 0)
            }
            state.addView(
                LinearLayout(ctx).apply {
                    orientation = HORIZONTAL
                    layoutDirection = View.LAYOUT_DIRECTION_RTL
                    gravity = Gravity.CENTER_VERTICAL
                    addView(pill)
                    addView(statusText)
                },
            )
            state.addView(progressText)
            addView(state)

            banner = ui.text("", ui.sp(13f), ui.type.regular(13f).second, ui.pal.danger).apply {
                setPadding(0, ui.dp(Dimens.S), 0, 0)
                visibility = GONE
            }
            addView(banner)

            resultCard = ui.card(2).apply {
                addView(ui.text("تم الاستلام", ui.sp(16f), ui.type.title(16f).second, ui.pal.ok))
                resultText = ui.text("", ui.sp(14f), ui.type.regular(14f).second, ui.pal.text).apply {
                    setPadding(0, ui.dp(Dimens.S), 0, ui.dp(Dimens.S))
                }
                addView(resultText)
                addView(
                    LinearLayout(ctx).apply {
                        orientation = HORIZONTAL
                        layoutDirection = View.LAYOUT_DIRECTION_RTL
                        addView(c.pill("نسخ", ui.pal.accent).apply { setOnClickListener { a.onCopy() } })
                        addView(
                            c.pill("مشاركة", ui.pal.accent).apply {
                                setPadding(ui.dp(Dimens.S), ui.dp(Dimens.S), ui.dp(Dimens.S), ui.dp(Dimens.S))
                                setOnClickListener { a.onShare() }
                            },
                        )
                    },
                )
                visibility = GONE
            }
            addView(resultCard)

            addView(c.secondaryButton("قراءة من صورة محفوظة") { a.onPickImage() })
            addView(c.secondaryButton("ابدأ من جديد") { a.onReset() })
        }

        /** Attach the camera preview. Safe to call repeatedly with the same view. */
        fun setPreview(view: View?) {
            if (view == null) return
            preview = view
            if (view.parent === stage) return
            try {
                (view.parent as? android.view.ViewGroup)?.removeView(view)
                stage.addView(
                    view,
                    FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT),
                )
            } catch (e: Throwable) {
                // Never let the camera surface take the app down: say it here.
                showBanner("تعذر عرض الكاميرا: " + (e.message ?: e.javaClass.simpleName))
            }
        }

        /** Show a failure inside the screen instead of opening the error screen. */
        fun showBanner(message: String) {
            banner.text = message
            banner.visibility = VISIBLE
        }

        fun clearBanner() {
            banner.visibility = GONE
        }

        /** Update what the screen shows. Adds no views. */
        fun update(s: Receive) {
            pill.text = if (s.total == 0) "في الانتظار" else "${s.received} / ${s.total}"
            statusText.text = s.status
            progressText.text = s.progress
            progressText.visibility = if (s.progress.isEmpty()) GONE else VISIBLE

            cameraCard.visibility = if (s.cameraError != null) VISIBLE else GONE
            cameraErrorText.text = s.cameraError ?: ""
            stage.visibility = if (s.cameraError != null) GONE else VISIBLE

            if (s.result != null) {
                resultText.text = s.result
                resultCard.visibility = VISIBLE
            } else {
                resultCard.visibility = GONE
            }
        }
    }

    fun receive(
        ctx: Context,
        s: Receive,
        a: ReceiveActions,
        onBack: () -> Unit,
        cameraPreview: View? = null,
    ): View {
        val view = ReceiveView(ctx, a, onBack)
        view.update(s)
        view.setPreview(cameraPreview)
        return view
    }

    // ---- full screen -----------------------------------------------------

    data class FullScreen(val picture: Bitmap?, val caption: String)

    /** Full-screen view for another phone's camera: the mark, nothing else. */
    class FullScreenView(ctx: Context) : LinearLayout(ctx) {
        private val ui = Ui(ctx)
        val image: ImageView = ImageView(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, 0, 1f)
            setBackgroundColor(0xFFFFFFFF.toInt())
            scaleType = ImageView.ScaleType.FIT_CENTER
        }
        val caption: TextView = ui.text("", ui.sp(15f), ui.type.regular(15f).second, 0xFFFFFFFF.toInt(), Gravity.CENTER).apply {
            setPadding(0, ui.dp(20), 0, ui.dp(20))
        }

        init {
            orientation = VERTICAL
            setBackgroundColor(0xFF000000.toInt())
            gravity = Gravity.CENTER
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            addView(image)
            addView(caption)
        }

        fun show(picture: Bitmap?, text: String) {
            image.setImageBitmap(picture)
            caption.text = text
        }
    }

    fun fullScreen(ctx: Context, s: FullScreen, onBack: () -> Unit): View {
        val view = FullScreenView(ctx)
        view.show(s.picture, s.caption)
        view.image.setOnClickListener { onBack() }
        return view
    }

    // ---- session ---------------------------------------------------------

    data class Session(
        val fingerprint: String,
        val peerFingerprint: String?,
        val state: String,
        val report: String?,
        val encrypted: Boolean,
    )

    class SessionActions(
        val onRunLocalSession: () -> Unit,
        val onPeerKey: (String) -> Unit,
        val onCopyFingerprint: () -> Unit,
    )

    fun session(ctx: Context, s: Session, a: SessionActions, onBack: () -> Unit): View {
        val ui = Ui(ctx)
        val c = Components(ui)
        val root = c.screen("جلسة", "مصادقة الطرف الآخر ثم تبادل مشفّر", onBack)

        root.addView(
            ui.card().apply {
                addView(
                    LinearLayout(ctx).apply {
                        orientation = LinearLayout.HORIZONTAL
                        layoutDirection = View.LAYOUT_DIRECTION_RTL
                        gravity = Gravity.CENTER_VERTICAL
                        addView(c.pill(s.state, if (s.encrypted) ui.pal.ok else ui.pal.textDim))
                        addView(
                            ui.text(if (s.encrypted) "التشفير يعمل" else "لا جلسة بعد", ui.sp(12f), ui.type.regular(12f).second, ui.pal.textFaint).apply {
                                setPadding(0, 0, ui.dp(Dimens.S), 0)
                            },
                        )
                    },
                )
                addView(c.valueChip("بصمة هذا الجهاز", s.fingerprint, "نسخ", a.onCopyFingerprint))
                if (s.peerFingerprint != null) {
                    root.addView(c.valueChip("بصمة الطرف الآخر", s.peerFingerprint, "", null))
                }
            },
        )

        root.addView(
            ui.card().apply {
                addView(ui.text("مفتاح الطرف الآخر", ui.sp(13f), ui.type.bodyMedium(13f).second, ui.pal.textDim))
                val field = EditText(ctx).apply {
                    hint = "٦٤ حرفًا سداسيًا"
                    setTextColor(ui.pal.text)
                    setHintTextColor(ui.pal.textFaint)
                    setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.sp(14f))
                    typeface = ui.type.mono(14f).second
                    setBackgroundColor(0)
                    layoutDirection = View.LAYOUT_DIRECTION_LTR
                }
                addView(field)
                addView(c.secondaryButton("تحقق من المفتاح") { a.onPeerKey(field.text.toString()) })
            },
        )

        root.addView(
            ui.card().apply {
                addView(ui.text("تجربة كاملة على هذا الجهاز", ui.sp(16f), ui.type.title(16f).second, ui.pal.text))
                addView(
                    ui.text(
                        "مصافحة حقيقية بين هويتين داخل نفس التطبيق: تبادل مفاتيح، تشفير، رفض إعادة الإرسال، وإشعار استلام.",
                        ui.sp(13f),
                        ui.type.regular(13f).second,
                        ui.pal.textDim,
                    ).apply { setPadding(0, ui.dp(Dimens.XS), 0, ui.dp(Dimens.S)) },
                )
                addView(c.primaryButton("تشغيل الجلسة") { a.onRunLocalSession() })
                if (s.report != null) {
                    addView(
                        ui.text(s.report, ui.sp(12f), ui.type.mono(12f).second, ui.pal.textDim).apply {
                            setPadding(0, ui.dp(Dimens.M), 0, 0)
                        },
                    )
                }
            },
        )
        return root
    }

    // ---- history ---------------------------------------------------------

    data class HistoryItem(val time: String, val sent: Boolean, val frames: Int, val preview: String)

    fun history(ctx: Context, items: List<HistoryItem>, onOpen: (Int) -> Unit, onBack: () -> Unit): View {
        val ui = Ui(ctx)
        val c = Components(ui)
        val root = c.screen("السجل", null, onBack)
        if (items.isEmpty()) {
            root.addView(c.emptyState("لا شيء بعد", "أنشئ رسالة أو استقبل واحدة لتظهر هنا"))
            return root
        }
        items.forEachIndexed { index, item ->
            root.addView(
                ui.card().apply {
                    isClickable = true
                    setOnClickListener { onOpen(index) }
                    addView(
                        LinearLayout(ctx).apply {
                            orientation = LinearLayout.HORIZONTAL
                            layoutDirection = View.LAYOUT_DIRECTION_RTL
                            gravity = Gravity.CENTER_VERTICAL
                            addView(c.pill(if (item.sent) "أرسلت" else "استلمت", if (item.sent) ui.pal.accent else ui.pal.ok))
                            addView(
                                ui.text(item.time, ui.sp(12f), ui.type.regular(12f).second, ui.pal.textFaint).apply {
                                    setPadding(0, 0, ui.dp(Dimens.S), 0)
                                },
                            )
                            addView(
                                LinearLayout(ctx).apply {
                                    layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
                                },
                            )
                            addView(ui.text("${item.frames} إطارًا", ui.sp(12f), ui.type.regular(12f).second, ui.pal.textFaint))
                        },
                    )
                    addView(
                        ui.text(item.preview, ui.sp(14f), ui.type.regular(14f).second, ui.pal.text).apply {
                            setPadding(0, ui.dp(Dimens.S), 0, 0)
                            maxLines = 2
                        },
                    )
                },
            )
        }
        return root
    }

    // ---- settings --------------------------------------------------------

    data class Settings(
        val version: String,
        val abi: Int,
        val maxTextBytes: Int,
        val engines: List<String>,
        val selftest: String,
        val dark: Boolean,
    )

    class SettingsActions(
        val onSelftest: () -> Unit,
        val onClearHistory: () -> Unit,
    )

    fun settings(ctx: Context, s: Settings, a: SettingsActions, onBack: () -> Unit): View {
        val ui = Ui(ctx)
        val c = Components(ui)
        val root = c.screen("الإعدادات", null, onBack)

        root.addView(
            ui.card().apply {
                addView(ui.text("المحرك", ui.sp(14f), ui.type.title(14f).second, ui.pal.text))
                addView(c.keyValue("نسخة التطبيق", "1.1"))
                addView(c.keyValue("المحرك", s.version))
                addView(c.keyValue("واجهة المكتبة", "ABI ${s.abi}"))
                addView(c.keyValue("نص في الإطار", "${s.maxTextBytes} بايت"))
                addView(c.keyValue("المظهر", if (s.dark) "داكن" else "فاتح"))
                addView(ui.divider())
                addView(ui.text("المحركات (${s.engines.size})", ui.sp(12f), ui.type.regular(12f).second, ui.pal.textDim))
                addView(
                    ui.text(s.engines.joinToString(" · "), ui.sp(12f), ui.type.mono(12f).second, ui.pal.textFaint).apply {
                        setPadding(0, ui.dp(Dimens.XS), 0, 0)
                        maxLines = 3
                        ellipsize = android.text.TextUtils.TruncateAt.END
                    },
                )
            },
        )

        root.addView(
            ui.card().apply {
                addView(ui.text("الاختبار الذاتي", ui.sp(16f), ui.type.title(16f).second, ui.pal.text))
                addView(
                    ui.text(s.selftest, ui.sp(13f), ui.type.regular(13f).second, ui.pal.textDim).apply {
                        setPadding(0, ui.dp(Dimens.XS), 0, ui.dp(Dimens.S))
                    },
                )
                addView(c.primaryButton("شغّل الاختبار") { a.onSelftest() })
            },
        )

        root.addView(c.listRow(R.drawable.ic_history, "مسح السجل", "حذف كل ما حُفظ على هذا الجهاز") { a.onClearHistory() })
        return root
    }
    // ---- developer -------------------------------------------------------

    data class Developer(val tab: Int = 0, val copied: String? = null)

    class DeveloperActions(
        val onTab: (Int) -> Unit,
        val onCopy: (String) -> Unit,
        val onBack: () -> Unit,
    )

    /** Real calls from the shipped SDK, one per language binding. */
    private val snippets: List<Pair<String, String>> = listOf(
        "Kotlin" to "val frame = Nayr.encodePayload(\n" +
            "    Nayr.ContentType.VCARD, \"بطاقة\", card.toByteArray())\n" +
            "val p = Nayr.decodePayload(frame)\n" +
            "// p.type · p.label · p.data",
        "Rust" to "let symbol = nayr_encode_payload(\n" +
            "    &enc, &Payload::vcard(card).with_label(\"بطاقة\"))?;\n" +
            "let p = nayr_decode_payload(&symbol)?;\n" +
            "// p.content_type · p.label · p.data",
        "C" to "nayr_encode_bytes(NAYR_CONTENT_VCARD, label, label_len,\n" +
            "                  card, card_len, frame, sizeof frame, &frame_len);\n" +
            "nayr_decode_payload(frame, frame_len, data, sizeof data, &data_len,\n" +
            "                    &type, lbl, sizeof lbl, &lbl_len);",
        "JS" to "const frame = nayr.encodePayload(6, \"بطاقة\", bytes);\n" +
            "const p = nayr.decodePayload(frame);\n" +
            "// p.type · p.label · p.data",
    )

    fun developer(ctx: Context, s: Developer, a: DeveloperActions): View {
        val ui = Ui(ctx)
        val c = Components(ui)
        val root = c.screen("قسم المطوّر", "صيغة NAYR — الدالتان والأنواع والحدود", a.onBack)

        val about = ui.card().apply {
            addView(ui.text("ما هي الصيغة", ui.sp(14f), ui.type.bodyMedium(14f).second, ui.pal.text))
            addView(
                ui.text(
                    "ناير صيغة مستقلة لتمثيل البيانات في رمز بصري: ترويسة ثابتة، ونوع محتوى، وبايتات، وفحص CRC. " +
                        "لا تعتمد على QR ولا Barcode ولا خدمة خارجية. أي تطبيق يولّد رمزًا بدالة واحدة ويقرأه بدالة واحدة.",
                    ui.sp(13f), ui.type.regular(13f).second, ui.pal.textDim,
                ).apply { setPadding(0, ui.dp(Dimens.S), 0, 0) },
            )
        }
        root.addView(about)

        root.addView(c.sectionTitle("الدالتان"))
        val tabs = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            setPadding(0, 0, 0, ui.dp(Dimens.S))
        }
        snippets.forEachIndexed { i, (name, _) ->
            val selected = s.tab == i
            tabs.addView(
                ui.text(name, ui.sp(12.5f), ui.type.bodyMedium(12.5f).second, if (selected) ui.pal.onAccent else ui.pal.textDim, Gravity.CENTER).apply {
                    isSingleLine = true
                    background = ui.rounded(if (selected) ui.pal.accent else ui.pal.surfaceAlt, 100f)
                    setPadding(ui.dp(Dimens.M), ui.dp(Dimens.S), ui.dp(Dimens.M), ui.dp(Dimens.S))
                    val lp = LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT,
                    )
                    lp.setMargins(0, 0, ui.dp(Dimens.XS), 0)
                    layoutParams = lp
                    setOnClickListener { a.onTab(i) }
                },
            )
        }
        root.addView(tabs)

        val code = snippets[s.tab.coerceIn(0, snippets.size - 1)].second
        val codeCard = ui.card().apply {
            addView(
                android.widget.HorizontalScrollView(ctx).apply {
                    isHorizontalScrollBarEnabled = false
                    addView(
                        ui.text(code, ui.sp(12f), ui.type.mono(12f).second, ui.pal.text).apply {
                            layoutDirection = View.LAYOUT_DIRECTION_LTR
                            gravity = Gravity.START
                            setTextIsSelectable(true)
                        },
                    )
                },
            )
            addView(
                c.secondaryButton(if (s.copied == snippets[s.tab].first) "نُسخ" else "نسخ الكود") { a.onCopy(code) },
            )
        }
        root.addView(codeCard)

        root.addView(c.sectionTitle("أنواع المحتوى"))
        val types = listOf(
            "1 · نص" to "UTF-8",
            "2 · ثنائي" to "أي بايتات",
            "3 · JSON" to "JSON مُتحقَّق",
            "4 · ملف" to "بايتات مع تسمية",
            "5 · رابط" to "URI",
            "6 · vCard" to "جهة اتصال",
            "7 · تذكرة" to "مخطط يحدده التطبيق",
        )
        root.addView(
            ui.card().apply {
                types.forEach { (name, body) ->
                    addView(
                        LinearLayout(ctx).apply {
                            orientation = LinearLayout.HORIZONTAL
                            layoutDirection = View.LAYOUT_DIRECTION_RTL
                            setPadding(0, ui.dp(Dimens.XS), 0, ui.dp(Dimens.XS))
                            addView(ui.text(name, ui.sp(13f), ui.type.bodyMedium(13f).second, ui.pal.text))
                            addView(View(ctx).apply {
                                layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
                            })
                            addView(
                                ui.text(body, ui.sp(12.5f), ui.type.regular(12.5f).second, ui.pal.textDim, Gravity.END).apply {
                                    maxLines = 1
                                    ellipsize = android.text.TextUtils.TruncateAt.END
                                },
                            )
                        },
                    )
                }
            },
        )

        root.addView(c.sectionTitle("حدود الحجم"))
        val limits = listOf(
            "رمز ثابت واحد" to "380 بايت",
            "تتابع ثابت" to "1 ميجابايت · 4096 إطارًا",
            "رمز متحرك (NAYR-MOTION-1)" to "2 بايت لكل إطار",
        )
        root.addView(
            ui.card().apply {
                limits.forEach { (name, body) ->
                    addView(
                        LinearLayout(ctx).apply {
                            orientation = LinearLayout.HORIZONTAL
                            layoutDirection = View.LAYOUT_DIRECTION_RTL
                            setPadding(0, ui.dp(Dimens.XS), 0, ui.dp(Dimens.XS))
                            addView(ui.text(name, ui.sp(13f), ui.type.regular(13f).second, ui.pal.text))
                            addView(View(ctx).apply {
                                layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
                            })
                            addView(
                                ui.text(body, ui.sp(12.5f), ui.type.bodyMedium(12.5f).second, ui.pal.accent, Gravity.END).apply {
                                    maxLines = 1
                                    ellipsize = android.text.TextUtils.TruncateAt.END
                                },
                            )
                        },
                    )
                }
            },
        )

        root.addView(
            ui.text(
                "الأرقام من قياسات المستودع: 484 بايت للإطار الثابت، منها 380 حمولة، وفك في 18–24 مللي ثانية.",
                ui.sp(11.5f), ui.type.regular(11.5f).second, ui.pal.textFaint,
            ).apply { setPadding(0, ui.dp(Dimens.M), 0, 0) },
        )
        return root
    }

    // ---- error -----------------------------------------------------------

    /** What the app shows instead of closing when something throws. */
    data class Error(
        val title: String = "حدث خطأ",
        val kind: String,
        val message: String,
        val frames: List<String>,
    )

    class ErrorActions(
        val onCopy: () -> Unit,
        val onRestart: () -> Unit,
        val onClose: () -> Unit,
    )

    fun error(ctx: Context, s: Error, a: ErrorActions): View {
        // The version is part of the error report: without it nobody can tell
        // which build produced the crash.
        val versionLine = if (Version.label.isEmpty()) "" else "النسخة ${Version.label}"
        val ui = Ui(ctx)
        val c = Components(ui)
        val root = c.screen("خطأ", "التطبيق اعترض الخطأ بدل أن يُغلق")

        val card = ui.card().apply {
            addView(ui.text(s.title, ui.sp(18f), ui.type.title(18f).second, ui.pal.text))
            if (versionLine.isNotEmpty()) {
                addView(ui.text(versionLine, ui.sp(12f), ui.type.regular(12f).second, ui.pal.textDim))
            }
            addView(
                ui.text(s.kind, ui.sp(13f), ui.type.mono(13f).second, ui.pal.danger).apply {
                    maxLines = 2
                    ellipsize = android.text.TextUtils.TruncateAt.END
                    setPadding(0, ui.dp(Dimens.S), 0, 0)
                },
            )
            if (s.message.isNotEmpty()) {
                addView(
                    ui.text(s.message, ui.sp(13f), ui.type.regular(13f).second, ui.pal.textDim).apply {
                        setPadding(0, ui.dp(Dimens.XS), 0, 0)
                    },
                )
            }
            addView(
                android.widget.HorizontalScrollView(ctx).apply {
                    isHorizontalScrollBarEnabled = false
                    setPadding(0, ui.dp(Dimens.S), 0, 0)
                    addView(
                        ui.text(s.frames.joinToString("\n"), ui.sp(11f), ui.type.mono(11f).second, ui.pal.textFaint).apply {
                            layoutDirection = View.LAYOUT_DIRECTION_LTR
                            gravity = Gravity.START
                        },
                    )
                },
            )
        }
        root.addView(card)
        root.addView(c.secondaryButton("نسخ التفاصيل") { a.onCopy() })
        root.addView(c.primaryButton("إعادة تشغيل التطبيق") { a.onRestart() })
        root.addView(c.secondaryButton("إغلاق") { a.onClose() })
        return root
    }

}
