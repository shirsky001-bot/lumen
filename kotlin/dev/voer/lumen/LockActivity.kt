package dev.voer.lumen

import android.app.Activity
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.GestureDetector
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.abs

/**
 * Lumen's optional lock screen in Minimal Mono: date, clock, battery, how many notifications there are (never what
 * they say). Plain Android views; egui is never started for it.
 *
 * Safety: this activity is shown *over* the system keyguard (showWhenLocked). The keyguard is never disabled. A swipe
 * up calls KeyguardManager.requestDismissKeyguard, so the phone's PIN / pattern / fingerprint decide; when the system
 * unlocks (also by fingerprint on its own sheet) this activity finishes and you are back where you were.
 * After a few seconds untouched it dims; a double tap wakes it again.
 */
class LockActivity : Activity() {
    private val h = Handler(Looper.getMainLooper())
    private lateinit var content: LinearLayout
    private lateinit var day: TextView
    private lateinit var date: TextView
    private lateinit var time: TextView
    private lateinit var battery: TextView
    private lateinit var notifs: TextView
    private var pull = 0f
    private var y0 = 0f
    private var dimmed = false
    private var asking = false

    private val tick = object : Runnable {
        override fun run() { refresh(); h.postDelayed(this, 1000) }
    }
    private val dimLater = Runnable { dim(true) }
    private val unlockRx = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) { if (i.action == Intent.ACTION_USER_PRESENT) leave() }
    }

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true)
            // launched when the screen goes off: it must not switch the screen back on by itself
            setTurnScreenOn(intent?.getBooleanExtra(EXTRA_WAKE, false) == true)
        } else {
            @Suppress("DEPRECATION")
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED)
        }
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LAYOUT_STABLE or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
            View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        val c = this
        val x = Mono.dp(c, 24f)
        val root = FrameLayout(c)
        root.setBackgroundColor(android.graphics.Color.BLACK)
        content = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; setPadding(x, Mono.dp(c, 56f), x, 0) }
        day = Mono.text(c, "", 60f)
        date = Mono.text(c, "", 60f)
        time = Mono.text(c, "", 120f).apply { setPadding(0, Mono.dp(c, 10f), 0, 0) }
        battery = Mono.text(c, "", 20f).apply { alpha = 0.85f; setPadding(0, Mono.dp(c, 24f), 0, Mono.dp(c, 12f)) }
        notifs = Mono.text(c, "", 20f).apply { alpha = 0.85f; setPadding(0, Mono.dp(c, 12f), 0, 0) }
        content.addView(day); content.addView(date); content.addView(time); content.addView(battery)
        content.addView(Mono.divider(c, 77)); content.addView(notifs)
        root.addView(content, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT))
        val hint = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            addView(Mono.text(c, "︿", 18f, Mono.DIM).apply { gravity = Gravity.CENTER })
            addView(Mono.text(c, "GESER KE ATAS UNTUK MEMBUKA", 16f, Mono.DIM).apply { gravity = Gravity.CENTER; setPadding(0, Mono.dp(c, 6f), 0, 0) })
        }
        root.addView(hint, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM).apply {
            bottomMargin = Mono.dp(c, 40f)
        })

        val taps = GestureDetector(c, object : GestureDetector.SimpleOnGestureListener() {
            override fun onDown(e: MotionEvent) = true
            override fun onDoubleTap(e: MotionEvent): Boolean { dim(false); return true }
        })
        root.setOnTouchListener { _, e ->
            taps.onTouchEvent(e)
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> { y0 = e.rawY; pull = 0f; poke() }
                MotionEvent.ACTION_MOVE -> {
                    if (!dimmed) {
                        pull = (y0 - e.rawY).coerceAtLeast(0f)
                        content.translationY = -pull * 0.5f
                        hint.translationY = -pull * 0.5f
                        content.alpha = (1f - pull / Mono.dp(c, 300f)).coerceIn(0.2f, 1f)
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    if (!dimmed && pull > Mono.dp(c, 120f)) unlock()
                    content.animate().translationY(0f).alpha(1f).setDuration(200).start()
                    hint.animate().translationY(0f).setDuration(200).start()
                    pull = 0f
                }
            }
            true
        }
        setContentView(root)
        try { registerReceiver(unlockRx, IntentFilter(Intent.ACTION_USER_PRESENT)) } catch (_: Throwable) {}
    }

    override fun onResume() {
        super.onResume()
        val km = getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
        // nothing to cover (no keyguard, or already unlocked): get out of the way. Right after the screen goes off the
        // keyguard may need a moment to engage, so look again before leaving.
        if (!km.isKeyguardLocked) h.postDelayed({ if (!km.isKeyguardLocked) leave() }, 1500)
        refresh()
        h.post(tick)
        dim(false)
    }

    override fun onPause() {
        super.onPause()
        h.removeCallbacks(tick)
        h.removeCallbacks(dimLater)
    }

    override fun onDestroy() {
        try { unregisterReceiver(unlockRx) } catch (_: Throwable) {}
        super.onDestroy()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() { /* back does nothing on the lock screen */ }

    private fun poke() {
        h.removeCallbacks(dimLater)
        if (!dimmed) h.postDelayed(dimLater, DIM_AFTER_MS)
    }

    /** Dimmed: content almost black and the screen at its lowest brightness. A double tap wakes it. */
    private fun dim(on: Boolean) {
        dimmed = on
        content.animate().alpha(if (on) 0.12f else 1f).setDuration(250).start()
        val lp = window.attributes
        lp.screenBrightness = if (on) 0.01f else WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
        window.attributes = lp
        poke()
    }

    private fun unlock() {
        val km = getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
        if (!km.isKeyguardLocked) { leave(); return }
        if (asking) return
        asking = true
        try {
            km.requestDismissKeyguard(this, object : KeyguardManager.KeyguardDismissCallback() {
                override fun onDismissSucceeded() { asking = false; leave() }
                override fun onDismissCancelled() { asking = false }
                override fun onDismissError() { asking = false }
            })
        } catch (t: Throwable) {
            asking = false
            android.util.Log.w("lumen-lock", "dismiss: $t")
        }
    }

    private fun leave() {
        if (isFinishing) return
        finish()
        @Suppress("DEPRECATION")
        overridePendingTransition(0, 0)
    }

    private fun refresh() {
        val cal = java.util.Calendar.getInstance()
        day.text = Mono.weekday(cal.get(java.util.Calendar.DAY_OF_WEEK))
        date.text = "${cal.get(java.util.Calendar.DAY_OF_MONTH)} ${Mono.month(cal.get(java.util.Calendar.MONTH))}"
        time.text = android.text.format.DateFormat.getTimeFormat(this).format(cal.time)
            .let { if (android.text.format.DateFormat.is24HourFormat(this)) it else it.replace(" ", "\u2009") }
        val bi = try { registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)) } catch (_: Throwable) { null }
        if (bi != null) {
            val level = bi.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
            val scale = bi.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1)
            val st = bi.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
            val charging = st == BatteryManager.BATTERY_STATUS_CHARGING || st == BatteryManager.BATTERY_STATUS_FULL
            battery.text = "BATERAI ${level * 100 / scale}%" + if (charging) " · MENGISI" else ""
        }
        // privacy: a count only, nothing from the notifications themselves
        val n = BadgeService.counts.values.sum()
        val show = LockGuard.showCount(this) && BadgeService.instance != null && n > 0
        notifs.visibility = if (show) View.VISIBLE else View.GONE
        notifs.text = "$n NOTIFIKASI"
    }

    companion object {
        const val EXTRA_WAKE = "dev.voer.lumen.WAKE"
        const val DIM_AFTER_MS = 8000L
    }
}
