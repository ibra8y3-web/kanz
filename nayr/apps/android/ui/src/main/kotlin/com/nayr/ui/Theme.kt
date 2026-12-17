package com.nayr.ui

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.content.res.ColorStateList
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.TextView
import androidx.core.content.res.ResourcesCompat

/**
 * The NAYR design system: one accent family, one spacing scale, three text
 * weights, and the shapes every screen reuses. Colours come from resources, so
 * light and dark themes are the same code with different values.
 */
class Palette(ctx: Context) {
    val accent = ctx.getColor(R.color.accent)
    val accentPressed = ctx.getColor(R.color.accent_pressed)
    val accentSoft = ctx.getColor(R.color.accent_soft)
    val onAccent = ctx.getColor(R.color.on_accent)
    val bg = ctx.getColor(R.color.bg)
    val surface = ctx.getColor(R.color.surface)
    val surfaceAlt = ctx.getColor(R.color.surface_alt)
    val outline = ctx.getColor(R.color.outline)
    val text = ctx.getColor(R.color.text)
    val textDim = ctx.getColor(R.color.text_dim)
    val textFaint = ctx.getColor(R.color.text_faint)
    val ok = ctx.getColor(R.color.ok)
    val warn = ctx.getColor(R.color.warn)
    val danger = ctx.getColor(R.color.danger)
    val scrim = ctx.getColor(R.color.scrim)
    val isNight: Boolean = (ctx.resources.configuration.uiMode and
        android.content.res.Configuration.UI_MODE_NIGHT_MASK) ==
        android.content.res.Configuration.UI_MODE_NIGHT_YES
}

/** Type ramp. Every screen uses these three faces and these sizes. */
class Type(ctx: Context) {
    private val regularTf: Typeface = ResourcesCompat.getFont(ctx, R.font.tajawal_regular) ?: Typeface.DEFAULT
    private val mediumTf: Typeface = ResourcesCompat.getFont(ctx, R.font.tajawal_medium) ?: Typeface.DEFAULT_BOLD
    private val boldTf: Typeface = ResourcesCompat.getFont(ctx, R.font.tajawal_bold) ?: Typeface.DEFAULT_BOLD

    val default: Typeface get() = regularTf

    fun display(size: Float = 30f) = size to boldTf
    fun title(size: Float = 20f) = size to boldTf
    fun regular(size: Float = 16f) = size to regularTf
    fun body(size: Float = 16f) = size to regularTf
    fun bodyMedium(size: Float = 16f) = size to mediumTf
    fun caption(size: Float = 13f) = size to regularTf
    fun mono(size: Float = 13f) = size to Typeface.MONOSPACE
}

/**
 * The version string every screen shows. The app sets it once at startup, so a
 * screenshot always says which build the user is looking at.
 */
object Version {
    @Volatile
    var label: String = ""
}

object Dimens {
    const val XS = 4
    const val S = 8
    const val M = 12
    const val L = 16
    const val XL = 24
    const val XXL = 32
    const val CARD_RADIUS = 22f
    const val CHIP_RADIUS = 100f
}

/** Small helpers that keep every screen on the same grid and rhythm. */
class Ui(val ctx: Context) {
    val pal = Palette(ctx)
    val type = Type(ctx)

    fun dp(v: Number): Int = TypedValue.applyDimension(
        TypedValue.COMPLEX_UNIT_DIP, v.toFloat(), ctx.resources.displayMetrics,
    ).toInt()

    /**
     * A text size that does not move with the system font scale: the value is
     * read as dp and handed to the view in pixels. A symbol tool has to look the
     * same on every phone, so text is sized the way the rest of the layout is.
     */
    fun sp(v: Float): Float = TypedValue.applyDimension(
        TypedValue.COMPLEX_UNIT_DIP, v, ctx.resources.displayMetrics,
    )

    fun text(
        s: CharSequence,
        size: Float = 16f,
        face: Typeface? = null,
        color: Int = pal.text,
        gravity: Int = Gravity.START,
    ): TextView = TextView(ctx).apply {
        text = s
        setTextSize(TypedValue.COMPLEX_UNIT_PX, size)
        typeface = face ?: type.default
        setTextColor(color)
        this.gravity = gravity
        includeFontPadding = false
        setLineSpacing(0f, 1.25f)
    }

    fun rounded(
        color: Int,
        radius: Float = Dimens.CARD_RADIUS,
        stroke: Int = Color.TRANSPARENT,
        strokeWidth: Int = 0,
    ): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(radius).toFloat()
        setColor(color)
        if (strokeWidth > 0) setStroke(dp(strokeWidth), stroke)
    }

    fun ripple(content: GradientDrawable, rippleColor: Int = pal.accentSoft): RippleDrawable =
        RippleDrawable(ColorStateList.valueOf(rippleColor), content, null)

    fun card(elevation: Int = 0): android.widget.LinearLayout = android.widget.LinearLayout(ctx).apply {
        orientation = android.widget.LinearLayout.VERTICAL
        background = rounded(pal.surface, Dimens.CARD_RADIUS, pal.outline, 1)
        setPadding(dp(Dimens.L), dp(Dimens.L), dp(Dimens.L), dp(Dimens.L))
        layoutParams = android.widget.LinearLayout.LayoutParams(
            android.widget.LinearLayout.LayoutParams.MATCH_PARENT,
            android.widget.LinearLayout.LayoutParams.WRAP_CONTENT,
        ).apply { bottomMargin = dp(Dimens.M) }
        if (elevation > 0) this.elevation = dp(elevation).toFloat()
    }

    fun spacer(h: Int): View = View(ctx).apply {
        layoutParams = android.widget.LinearLayout.LayoutParams(1, dp(h))
    }

    fun divider(): View = View(ctx).apply {
        layoutParams = android.widget.LinearLayout.LayoutParams(
            android.widget.LinearLayout.LayoutParams.MATCH_PARENT, dp(1),
        ).apply { topMargin = dp(Dimens.M); bottomMargin = dp(Dimens.M) }
        setBackgroundColor(pal.outline)
    }

    fun icon(res: Int, sizeDp: Int = 22, tint: Int? = null): android.widget.ImageView =
        android.widget.ImageView(ctx).apply {
            setImageResource(res)
            if (tint != null) setColorFilter(tint)
            layoutParams = android.widget.LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
        }

    /** The accent dot used by the status pill. */
    fun dot(color: Int, sizeDp: Int = 8): View = View(ctx).apply {
        background = rounded(color, 100f)
        layoutParams = android.widget.LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
    }
}
