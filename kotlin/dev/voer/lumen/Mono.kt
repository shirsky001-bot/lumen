package dev.voer.lumen

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.TextView

/** Minimal Mono for the native screens: black, white, one grey, hairline outlines, a condensed bold face. */
internal object Mono {
    const val WHITE = Color.WHITE
    val DIM = Color.rgb(150, 150, 150)
    val LINE = Color.argb(60, 255, 255, 255)
    val SHEET = Color.argb(245, 0, 0, 0)
    val condensed: Typeface = Typeface.create("sans-serif-condensed", Typeface.BOLD)
    val body: Typeface = Typeface.create("sans-serif", Typeface.NORMAL)

    fun dp(c: Context, v: Float): Int = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, c.resources.displayMetrics).toInt()

    fun text(c: Context, s: String, sp: Float, color: Int = WHITE, face: Typeface = condensed): TextView =
        TextView(c).apply {
            text = s
            setTextColor(color)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, sp)
            typeface = face
            includeFontPadding = false
        }

    fun outline(c: Context, radiusDp: Float, filled: Boolean = false): GradientDrawable =
        GradientDrawable().apply {
            cornerRadius = dp(c, radiusDp).toFloat()
            setStroke(dp(c, 1f).coerceAtLeast(1), if (filled) WHITE else LINE)
            setColor(if (filled) WHITE else Color.TRANSPARENT)
        }

    fun divider(c: Context, alpha: Int = 60): View = View(c).apply {
        setBackgroundColor(Color.argb(alpha, 255, 255, 255))
        layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(c, 1f).coerceAtLeast(1))
    }

    /** An outlined button with a centred label. */
    fun pill(c: Context, label: String, onClick: () -> Unit): TextView = text(c, label, 14f, WHITE, condensed).apply {
        gravity = Gravity.CENTER
        background = outline(c, 22f)
        val p = dp(c, 12f)
        setPadding(p, p, p, p)
        isClickable = true
        setOnClickListener { onClick() }
    }

    fun weekday(dow: Int): String = arrayOf("MINGGU", "SENIN", "SELASA", "RABU", "KAMIS", "JUMAT", "SABTU")[(dow - 1).coerceIn(0, 6)]
    fun month(m: Int): String = arrayOf("JAN", "FEB", "MAR", "APR", "MEI", "JUN", "JUL", "AGU", "SEP", "OKT", "NOV", "DES")[m.coerceIn(0, 11)]
}
