package com.nayr.ui

import android.view.Gravity
import android.view.View
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

/**
 * The components every screen is built from. Nothing here knows about the
 * engine: screens pass in text and callbacks, so the same code renders on a
 * phone and in the screenshot tests.
 */
class Components(val ui: Ui) {
    private val pal = ui.pal
    private val type = ui.type

    fun screen(title: String, subtitle: String? = null, onBack: (() -> Unit)? = null): LinearLayout {
        val root = LinearLayout(ui.ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(pal.bg)
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            setPadding(ui.dp(Dimens.L), ui.dp(Dimens.XL), ui.dp(Dimens.L), ui.dp(Dimens.XXL))
        }
        if (onBack != null) {
            root.addView(header(title, onBack))
        } else {
            root.addView(
                ui.text(title, ui.sp(30f), type.title(30f).second, pal.text).apply {
                    maxLines = 1
                    ellipsize = android.text.TextUtils.TruncateAt.END
                    setPadding(0, ui.dp(Dimens.S), 0, ui.dp(Dimens.XS))
                },
            )
        }
        if (subtitle != null) {
            root.addView(
                ui.text(subtitle, ui.sp(15f), type.regular(15f).second, pal.textDim).apply {
                    maxLines = 2
                    ellipsize = android.text.TextUtils.TruncateAt.END
                    setPadding(0, 0, 0, ui.dp(Dimens.L))
                },
            )
        }
        return root
    }

    fun header(title: String, onBack: () -> Unit): LinearLayout =
        LinearLayout(ui.ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            setPadding(0, ui.dp(Dimens.S), 0, ui.dp(Dimens.M))
            val back = ui.text("رجوع", ui.sp(15f), type.bodyMedium(15f).second, pal.accent).apply {
                setPadding(ui.dp(Dimens.S), ui.dp(Dimens.S), ui.dp(Dimens.S), ui.dp(Dimens.S))
                setOnClickListener { onBack() }
            }
            addView(
                ui.text(title, ui.sp(19f), type.title(19f).second, pal.text).apply {
                    maxLines = 1
                    ellipsize = android.text.TextUtils.TruncateAt.END
                    setPadding(0, 0, ui.dp(Dimens.M), 0)
                },
            )
            addView(View(ui.ctx).apply {
                layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
            })
            if (Version.label.isNotEmpty()) {
                addView(
                    ui.text(Version.label, ui.sp(11f), type.regular(11f).second, pal.textFaint).apply {
                        setPadding(0, 0, ui.dp(Dimens.S), 0)
                    },
                )
            }
            addView(back)
        }

    fun sectionTitle(text: String): TextView =
        ui.text(text, ui.sp(14f), type.bodyMedium(14f).second, pal.textDim).apply {
            setPadding(ui.dp(Dimens.XS), ui.dp(Dimens.S), ui.dp(Dimens.XS), ui.dp(Dimens.S))
        }

    /** Status pill: coloured dot, one line of text, engine-fed. */
    fun pill(text: String, color: Int, soft: Boolean = true): LinearLayout =
        LinearLayout(ui.ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            background = ui.rounded(if (soft) withAlpha(color, 0.14f) else color, Dimens.CHIP_RADIUS)
            setPadding(ui.dp(Dimens.M), ui.dp(Dimens.S), ui.dp(Dimens.M), ui.dp(Dimens.S))
            addView(ui.dot(color))
            addView(
                ui.text(text, ui.sp(12.5f), type.bodyMedium(12.5f).second, color).apply {
                    maxLines = 1
                    ellipsize = android.text.TextUtils.TruncateAt.END
                    setPadding(0, 0, ui.dp(Dimens.S), 0)
                },
            )
        }

    private fun withAlpha(color: Int, alpha: Float): Int = (color and 0x00FFFFFF) or
        ((alpha * 255).toInt() shl 24)

    /** A big tappable card: icon badge, title, one line, chevron. */
    fun actionCard(iconRes: Int, title: String, subtitle: String, onClick: () -> Unit): LinearLayout =
        ui.card(1).apply {
            background = ui.ripple(ui.rounded(pal.surface, Dimens.CARD_RADIUS, pal.outline, 1))
            isClickable = true
            isFocusable = true
            setOnClickListener { onClick() }
            addView(
                LinearLayout(ui.ctx).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                    layoutDirection = View.LAYOUT_DIRECTION_RTL
                    addView(iconBadge(iconRes, 42))
                    addView(
                        LinearLayout(ui.ctx).apply {
                            orientation = LinearLayout.VERTICAL
                            setPadding(ui.dp(Dimens.M), 0, 0, 0)
                            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
                            addView(ui.text(title, ui.sp(18f), type.title(18f).second, pal.text))
                            addView(
                                ui.text(subtitle, ui.sp(13f), type.regular(13f).second, pal.textDim).apply {
                                    setPadding(0, ui.dp(Dimens.XS), 0, 0)
                                },
                            )
                        },
                    )
                },
            )
        }

    fun iconBadge(iconRes: Int, sizeDp: Int = 40): LinearLayout =
        LinearLayout(ui.ctx).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            background = ui.rounded(pal.accentSoft, 14f)
            layoutParams = LinearLayout.LayoutParams(ui.dp(sizeDp), ui.dp(sizeDp))
            addView(ui.icon(iconRes, (sizeDp * 0.5).toInt(), pal.accent))
        }

    /** A quiet list row: icon, title, optional subtitle, chevron. */
    fun listRow(iconRes: Int, title: String, subtitle: String?, onClick: () -> Unit): LinearLayout =
        LinearLayout(ui.ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            isClickable = true
            background = ui.ripple(ui.rounded(pal.surface, Dimens.CARD_RADIUS, pal.outline, 1))
            setPadding(ui.dp(Dimens.L), ui.dp(Dimens.S + 2), ui.dp(Dimens.L), ui.dp(Dimens.S + 2))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { bottomMargin = ui.dp(Dimens.S) }
            setOnClickListener { onClick() }
            addView(iconBadge(iconRes, 36))
            addView(
                LinearLayout(ui.ctx).apply {
                    orientation = LinearLayout.VERTICAL
                    layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
                    setPadding(ui.dp(Dimens.M), 0, 0, 0)
                    addView(ui.text(title, ui.sp(16f), type.bodyMedium(16f).second, pal.text))
                    if (subtitle != null) {
                        addView(
                            ui.text(subtitle, ui.sp(12f), type.regular(12f).second, pal.textFaint).apply {
                                setPadding(0, ui.dp(2), 0, 0)
                            },
                        )
                    }
                },
            )
            addView(ui.text("‹", ui.sp(20f), type.regular(20f).second, pal.textFaint))
        }

    fun primaryButton(text: String, enabled: Boolean = true, onClick: () -> Unit): TextView =
        ui.text(text, ui.sp(16f), type.title(16f).second, if (enabled) pal.onAccent else pal.textFaint, Gravity.CENTER).apply {
            background = ui.ripple(ui.rounded(if (enabled) pal.accent else pal.surfaceAlt, 16f))
            setPadding(0, ui.dp(Dimens.L), 0, ui.dp(Dimens.L))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = ui.dp(Dimens.M) }
            if (enabled) setOnClickListener { onClick() } else alpha = 0.6f
        }

    fun secondaryButton(text: String, onClick: () -> Unit): TextView =
        ui.text(text, ui.sp(15f), type.bodyMedium(15f).second, pal.accent, Gravity.CENTER).apply {
            background = ui.ripple(ui.rounded(pal.accentSoft, 16f))
            setPadding(0, ui.dp(Dimens.M), 0, ui.dp(Dimens.M))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = ui.dp(Dimens.S) }
            setOnClickListener { onClick() }
        }

    /** Copyable value chip, used for the device fingerprint. */
    fun valueChip(label: String, value: String, actionLabel: String, onAction: (() -> Unit)?): LinearLayout =
        LinearLayout(ui.ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            background = ui.rounded(pal.surfaceAlt, 18f)
            setPadding(ui.dp(Dimens.M), ui.dp(Dimens.M), ui.dp(Dimens.M), ui.dp(Dimens.M))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = ui.dp(Dimens.S) }
            addView(ui.text(label, ui.sp(12f), type.regular(12f).second, pal.textFaint))
            addView(
                LinearLayout(ui.ctx).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                    layoutDirection = View.LAYOUT_DIRECTION_RTL
                    setPadding(0, ui.dp(Dimens.XS), 0, 0)
                    addView(
                        ui.text(value, ui.sp(14f), type.mono(14f).second, pal.text).apply {
                            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
                        },
                    )
                    if (onAction != null) {
                        addView(
                            ui.text(actionLabel, ui.sp(13f), type.bodyMedium(13f).second, pal.accent).apply {
                                setPadding(ui.dp(Dimens.S), ui.dp(2), 0, ui.dp(2))
                                setOnClickListener { onAction() }
                            },
                        )
                    }
                },
            )
        }

    /** Label above a value, the workhorse of the status and settings screens. */
    fun keyValue(key: String, value: String, mono: Boolean = false): LinearLayout =
        LinearLayout(ui.ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            setPadding(0, ui.dp(Dimens.XS), 0, ui.dp(Dimens.XS))
            addView(
                ui.text(key, ui.sp(13f), type.regular(13f).second, pal.textDim).apply { maxLines = 1 },
            )
            addView(View(ui.ctx).apply { layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
            addView(
                ui.text(value, ui.sp(12.5f), if (mono) type.mono(12.5f).second else type.bodyMedium(12.5f).second, pal.text, Gravity.END).apply {
                    maxLines = 1
                    maxWidth = ui.dp(200)
                    ellipsize = android.text.TextUtils.TruncateAt.END
                    setPadding(ui.dp(Dimens.S), 0, 0, 0)
                },
            )
        }

    fun emptyState(title: String, body: String): LinearLayout =
        LinearLayout(ui.ctx).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            layoutDirection = View.LAYOUT_DIRECTION_RTL
            setPadding(ui.dp(Dimens.XL), ui.dp(Dimens.XXL), ui.dp(Dimens.XL), ui.dp(Dimens.XXL))
            addView(iconBadge(R.drawable.ic_history, 64))
            addView(
                ui.text(title, ui.sp(17f), type.title(17f).second, pal.text, Gravity.CENTER).apply {
                    setPadding(0, ui.dp(Dimens.L), 0, ui.dp(Dimens.XS))
                },
            )
            addView(ui.text(body, ui.sp(13f), type.regular(13f).second, pal.textDim, Gravity.CENTER))
        }

    fun preview(image: ImageView, heightDp: Int = 260): ImageView = image.apply {
        layoutParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, ui.dp(heightDp),
        ).apply { topMargin = ui.dp(Dimens.M); bottomMargin = ui.dp(Dimens.M) }
        background = ui.rounded(0xFFFFFFFF.toInt(), 18f, pal.outline, 1)
        scaleType = ImageView.ScaleType.FIT_CENTER
        setPadding(ui.dp(Dimens.M), ui.dp(Dimens.M), ui.dp(Dimens.M), ui.dp(Dimens.M))
    }
}
