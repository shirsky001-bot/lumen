package dev.voer.lumen

import android.app.Activity
import android.app.Notification
import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import android.service.notification.StatusBarNotification
import android.view.GestureDetector
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import kotlin.math.abs

/**
 * Lumen's notification panel (swipe down on home), plain Android views in Minimal Mono. Notifications come from
 * BadgeService (the listener the user already allows for badges): tap opens one, a sideways swipe dismisses it.
 * Quick tiles: flashlight, Wi-Fi, Bluetooth, Settings. "Hapus semua" clears what can be cleared; "Panel sistem" opens
 * the phone's own shade. A swipe up, back, or a tap below the sheet closes it.
 */
class PanelActivity : Activity() {
    private lateinit var list: LinearLayout
    private lateinit var torchTile: TextView
    private lateinit var sheet: LinearLayout
    private var closing = false

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        try {
            build()
            Panel.started = true
        } catch (t: Throwable) {
            // never leave a half-built panel: say what happened and show the phone's own shade instead
            Panel.started = true
            Glue.fail(this, "panel: PanelActivity.onCreate crashed", t)
            Panel.expandSystem(this)
            finish()
        }
    }

    private fun build() {
        window.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS)
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LAYOUT_STABLE or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        val c = this
        val pad = Mono.dp(c, 20f)

        val root = FrameLayout(c)
        root.setBackgroundColor(Mono.SHEET)
        sheet = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; setPadding(pad, pad, pad, pad) }

        // header: NOTIFIKASI + date
        val cal = java.util.Calendar.getInstance()
        sheet.addView(Mono.text(c, "NOTIFIKASI", 34f))
        sheet.addView(Mono.text(c, "${Mono.weekday(cal.get(java.util.Calendar.DAY_OF_WEEK))} ${cal.get(java.util.Calendar.DAY_OF_MONTH)} ${Mono.month(cal.get(java.util.Calendar.MONTH))}", 16f, Mono.DIM).apply {
            setPadding(0, Mono.dp(c, 4f), 0, Mono.dp(c, 16f))
        })

        // quick tiles
        val tiles = LinearLayout(c).apply { orientation = LinearLayout.HORIZONTAL }
        torchTile = tile("SENTER") {
            Panel.torch(this)
            styleTorch()
        }
        styleTorch()
        tiles.addView(torchTile, tileLp(0))
        tiles.addView(tile("WI-FI") { Panel.openSettings(this, 0); close() }, tileLp(1))
        tiles.addView(tile("BLUETOOTH") { Panel.openSettings(this, 1); close() }, tileLp(1))
        tiles.addView(tile("SETELAN") { Panel.openSettings(this, 3); close() }, tileLp(1))
        sheet.addView(tiles)
        sheet.addView(View(c), LinearLayout.LayoutParams(1, Mono.dp(c, 16f)))
        sheet.addView(Mono.divider(c))

        // notification list
        list = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
        val scroll = ScrollView(c).apply { isVerticalScrollBarEnabled = false; overScrollMode = View.OVER_SCROLL_NEVER; addView(list) }
        sheet.addView(scroll, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))

        // bottom buttons
        val buttons = LinearLayout(c).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, Mono.dp(c, 12f), 0, 0) }
        buttons.addView(Mono.pill(c, "HAPUS SEMUA") { Panel.dismissAll(); list.postDelayed({ rebuild() }, 150) }, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        buttons.addView(View(c), LinearLayout.LayoutParams(Mono.dp(c, 12f), 1))
        buttons.addView(Mono.pill(c, "PANEL SISTEM") { close(); Panel.expandSystem(this) }, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        sheet.addView(buttons)
        sheet.addView(Mono.text(c, "︿", 14f, Mono.DIM).apply { gravity = Gravity.CENTER; setPadding(0, Mono.dp(c, 8f), 0, 0) },
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))

        root.addView(sheet, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        // status / navigation bar space
        root.setOnApplyWindowInsetsListener { _, ins ->
            @Suppress("DEPRECATION")
            sheet.setPadding(pad, pad + ins.systemWindowInsetTop, pad, pad + ins.systemWindowInsetBottom)
            ins
        }
        // swipe up anywhere on the sheet closes it
        val fling = GestureDetector(c, object : GestureDetector.SimpleOnGestureListener() {
            override fun onDown(e: MotionEvent) = true
            override fun onFling(e1: MotionEvent?, e2: MotionEvent, vx: Float, vy: Float): Boolean {
                val dy = e2.y - (e1?.y ?: e2.y)
                if (vy < -800 && dy < -Mono.dp(c, 60f) && abs(vy) > abs(vx)) { close(); return true }
                return false
            }
        })
        root.setOnTouchListener { _, e -> fling.onTouchEvent(e) }
        sheet.setOnTouchListener { _, e -> fling.onTouchEvent(e) }
        setContentView(root)

        sheet.alpha = 0f
        sheet.translationY = -Mono.dp(c, 60f).toFloat()
        sheet.animate().alpha(1f).translationY(0f).setDuration(180).start()
        rebuild()
    }

    override fun onResume() {
        super.onResume()
        BadgeService.listener = Runnable { runOnUiThread { rebuild() } }
        rebuild()
    }

    override fun onPause() {
        super.onPause()
        BadgeService.listener = null
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() = close()

    private fun close() {
        if (closing) return
        closing = true
        sheet.animate().alpha(0f).translationY(-Mono.dp(this, 60f).toFloat()).setDuration(140).withEndAction {
            finish()
            @Suppress("DEPRECATION")
            overridePendingTransition(0, 0)
        }.start()
    }

    private fun tile(label: String, onClick: () -> Unit): TextView = Mono.text(this, label, 13f).apply {
        gravity = Gravity.CENTER
        background = Mono.outline(this@PanelActivity, 16f)
        val p = Mono.dp(this@PanelActivity, 6f)
        setPadding(p, Mono.dp(this@PanelActivity, 18f), p, Mono.dp(this@PanelActivity, 18f))
        isClickable = true
        setOnClickListener { onClick() }
    }

    private fun tileLp(i: Int) = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
        if (i > 0) leftMargin = Mono.dp(this@PanelActivity, 8f)
    }

    private fun styleTorch() {
        val on = Panel.torchState()
        torchTile.background = Mono.outline(this, 16f, on)
        torchTile.setTextColor(if (on) android.graphics.Color.BLACK else Mono.WHITE)
    }

    private fun ago(whenMs: Long): String {
        if (whenMs <= 0) return ""
        val m = ((System.currentTimeMillis() - whenMs) / 60_000).coerceAtLeast(0)
        return when {
            m == 0L -> "baru"
            m < 60 -> "$m mnt"
            m < 1440 -> "${m / 60} jam"
            else -> "${m / 1440} hr"
        }
    }

    private fun appLabel(pkg: String): String = try {
        packageManager.getApplicationLabel(packageManager.getApplicationInfo(pkg, 0)).toString()
    } catch (t: Throwable) { pkg }

    private fun rebuild() {
        try { rebuildList() } catch (t: Throwable) { Glue.fail(this, "panel: list failed", t) }
    }

    private fun rebuildList() {
        if (!::list.isInitialized) return
        list.removeAllViews()
        val c = this
        val s = BadgeService.instance
        if (s == null) {
            list.addView(Mono.text(c, "Lumen perlu akses notifikasi untuk menampilkan daftar ini.", 15f, Mono.DIM, Mono.body).apply {
                setPadding(0, Mono.dp(c, 16f), 0, Mono.dp(c, 12f))
            })
            list.addView(Mono.pill(c, "IZINKAN AKSES NOTIFIKASI") {
                try { startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (_: Throwable) {}
                close()
            })
            return
        }
        val all: List<StatusBarNotification> = try {
            (s.activeNotifications ?: emptyArray()).filter { n ->
                val no = n.notification
                (no.flags and Notification.FLAG_GROUP_SUMMARY) == 0 &&
                    (no.extras?.getCharSequence(Notification.EXTRA_TITLE) != null || no.extras?.getCharSequence(Notification.EXTRA_TEXT) != null)
            }.sortedByDescending { it.postTime }
        } catch (t: Throwable) { emptyList() }
        if (all.isEmpty()) {
            list.addView(Mono.text(c, "Tidak ada notifikasi", 16f, Mono.DIM).apply { setPadding(0, Mono.dp(c, 24f), 0, 0); gravity = Gravity.CENTER },
                LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
            return
        }
        for (n in all) list.addView(row(n))
    }

    private fun row(n: StatusBarNotification): View {
        val c = this
        val ex = n.notification.extras
        val title = ex?.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
        val body = ex?.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty()
        val box = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; setPadding(0, Mono.dp(c, 12f), 0, Mono.dp(c, 12f)) }
        val top = LinearLayout(c).apply { orientation = LinearLayout.HORIZONTAL }
        top.addView(Mono.text(c, appLabel(n.packageName).uppercase(), 12f, Mono.DIM), LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        top.addView(Mono.text(c, ago(n.postTime), 12f, Mono.DIM))
        box.addView(top)
        if (title.isNotEmpty()) box.addView(Mono.text(c, title, 17f).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, Mono.dp(c, 4f), 0, 0) })
        if (body.isNotEmpty()) box.addView(Mono.text(c, body, 14f, Mono.DIM, Mono.body).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, Mono.dp(c, 2f), 0, 0) })
        val wrap = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; addView(box); addView(Mono.divider(c, 40)) }

        // tap opens; sideways swipe dismisses (clearable only)
        val slop = ViewConfiguration.get(c).scaledTouchSlop
        var x0 = 0f; var y0 = 0f; var sideways = false; var moved = false
        wrap.setOnTouchListener { v, e ->
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> { x0 = e.rawX; y0 = e.rawY; sideways = false; moved = false; true }
                MotionEvent.ACTION_MOVE -> {
                    val dx = e.rawX - x0; val dy = e.rawY - y0
                    if (!sideways && !moved && abs(dx) > slop && abs(dx) > abs(dy)) { sideways = n.isClearable; moved = true; v.parent.requestDisallowInterceptTouchEvent(sideways) }
                    else if (!moved && abs(dy) > slop) moved = true
                    if (sideways) { v.translationX = dx; v.alpha = (1f - abs(dx) / v.width).coerceIn(0.2f, 1f) }
                    true
                }
                MotionEvent.ACTION_UP -> {
                    if (sideways) {
                        val dx = e.rawX - x0
                        if (abs(dx) > v.width * 0.35f) {
                            v.animate().translationX(if (dx > 0) v.width.toFloat() else -v.width.toFloat()).alpha(0f).setDuration(150).withEndAction {
                                list.removeView(v)
                                Panel.dismiss(n.key)
                            }.start()
                        } else v.animate().translationX(0f).alpha(1f).setDuration(150).start()
                    } else if (!moved) {
                        Panel.open(n.key)
                        close()
                    }
                    true
                }
                MotionEvent.ACTION_CANCEL -> { v.animate().translationX(0f).alpha(1f).setDuration(150).start(); true }
                else -> false
            }
        }
        return wrap
    }
}
