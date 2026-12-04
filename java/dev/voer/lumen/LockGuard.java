package dev.voer.lumen;

import android.app.Activity;
import android.app.KeyguardManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.Build;
import android.os.IBinder;

/**
 * Optional Lumen lock screen (off by default). This never turns the system keyguard off: Lumen's lock screen is
 * LumenActivity shown *over* the keyguard (setShowWhenLocked), and unlocking goes through
 * KeyguardManager.requestDismissKeyguard, so the phone's own PIN / pattern / fingerprint still decide. If anything
 * here fails (service killed by Funtouch, activity not brought up, a crash) the stock lock screen is what you see.
 *
 * The foreground service only listens for the screen turning off and then brings LumenActivity to the front with
 * EXTRA_LOCK, so the Lumen lock screen is ready when the screen comes back on.
 */
public final class LockGuard extends Service {
    static final String EXTRA_LOCK = "dev.voer.lumen.LOCK";
    private static final String CHANNEL = "lumen-lock";
    /** set by LumenActivity when it was brought up for locking; taken by Rust */
    static volatile boolean requested = false;
    /** set when the system says the keyguard went away after our dismiss request; taken by Rust */
    static volatile boolean unlocked = false;

    private BroadcastReceiver rx;

    @Override public IBinder onBind(Intent i) { return null; }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        try {
            NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
            Notification.Builder b;
            if (Build.VERSION.SDK_INT >= 26) {
                nm.createNotificationChannel(new NotificationChannel(CHANNEL, "Lumen lock screen", NotificationManager.IMPORTANCE_MIN));
                b = new Notification.Builder(this, CHANNEL);
            } else {
                b = new Notification.Builder(this);
            }
            Notification n = b.setSmallIcon(android.R.drawable.ic_lock_idle_lock).setContentTitle("Lumen lock screen aktif").setOngoing(true).build();
            if (Build.VERSION.SDK_INT >= 34) startForeground(7, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            else startForeground(7, n);
        } catch (Throwable t) {
            android.util.Log.w("lumen-lock", "no foreground: " + t);
        }
        if (rx == null) {
            rx = new BroadcastReceiver() {
                @Override public void onReceive(Context c, Intent i) {
                    if (!Intent.ACTION_SCREEN_OFF.equals(i.getAction())) return;
                    try {
                        // Lumen is the home app, which Android lets start activities from the background.
                        // Funtouch also wants "Tampilkan jendela pop-up saat di latar belakang" allowed.
                        Intent a = new Intent(c, LumenActivity.class).putExtra(EXTRA_LOCK, true)
                                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
                        c.startActivity(a);
                    } catch (Throwable t) {
                        android.util.Log.w("lumen-lock", "could not bring Lumen up: " + t);
                    }
                }
            };
            IntentFilter f = new IntentFilter(Intent.ACTION_SCREEN_OFF);
            registerReceiver(rx, f);
        }
        return START_STICKY;
    }

    @Override public void onDestroy() {
        if (rx != null) {
            try { unregisterReceiver(rx); } catch (Throwable ignored) {}
            rx = null;
        }
        super.onDestroy();
    }

    // ───────────── called from Rust (through JNI) ─────────────

    public static void enable(Activity a, boolean on) {
        Intent i = new Intent(a, LockGuard.class);
        try {
            if (!on) { a.stopService(i); return; }
            if (Build.VERSION.SDK_INT >= 26) a.startForegroundService(i); else a.startService(i);
        } catch (Throwable t) {
            android.util.Log.w("lumen-lock", "service: " + t);
        }
    }

    public static boolean takeRequested() { boolean r = requested; requested = false; return r; }
    public static boolean takeUnlocked() { boolean r = unlocked; unlocked = false; return r; }

    public static boolean keyguardLocked(Activity a) {
        try {
            return ((KeyguardManager) a.getSystemService(Context.KEYGUARD_SERVICE)).isKeyguardLocked();
        } catch (Throwable t) {
            return false;
        }
    }

    /** Show (or stop showing) LumenActivity over the keyguard. Only ever adds a window flag; the keyguard stays. */
    public static void show(final Activity a, final boolean on) {
        if (Build.VERSION.SDK_INT < 27) return;
        a.runOnUiThread(new Runnable() {
            @Override public void run() {
                try { a.setShowWhenLocked(on); } catch (Throwable ignored) {}
            }
        });
    }

    /** Swipe up: ask the system to unlock (PIN / fingerprint sheet if the phone has one). */
    public static void dismiss(final Activity a) {
        a.runOnUiThread(new Runnable() {
            @Override public void run() {
                try {
                    KeyguardManager km = (KeyguardManager) a.getSystemService(Context.KEYGUARD_SERVICE);
                    if (!km.isKeyguardLocked()) { unlocked = true; return; }
                    km.requestDismissKeyguard(a, new KeyguardManager.KeyguardDismissCallback() {
                        @Override public void onDismissSucceeded() { unlocked = true; }
                    });
                } catch (Throwable t) {
                    android.util.Log.w("lumen-lock", "dismiss: " + t);
                }
            }
        });
    }
}
