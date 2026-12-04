package dev.voer.lumen;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.IBinder;

/**
 * Optional Lumen lock screen (off by default). This never turns the system keyguard off: when the screen goes off
 * this foreground service brings up LockActivity (plain Android views, no egui), which is shown *over* the keyguard
 * (showWhenLocked). Unlocking goes through KeyguardManager.requestDismissKeyguard, so the phone's own PIN / pattern /
 * fingerprint decide. If anything here fails (service killed, activity start blocked) the stock lock screen shows.
 *
 * The setting lives here (SharedPreferences), so Rust only calls configure() when the user flips it.
 */
public final class LockGuard extends Service {
    private static final String CHANNEL = "lumen-lock";
    static final String PREFS = "lumen-lock";

    private BroadcastReceiver rx;

    static SharedPreferences prefs(Context c) { return c.getSharedPreferences(PREFS, Context.MODE_PRIVATE); }
    public static boolean enabled(Context c) { return prefs(c).getBoolean("on", false); }
    public static boolean showCount(Context c) { return prefs(c).getBoolean("count", true); }

    @Override public IBinder onBind(Intent i) { return null; }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        try {
            NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
            nm.createNotificationChannel(new NotificationChannel(CHANNEL, "Lumen lock screen", NotificationManager.IMPORTANCE_MIN));
            Notification n = new Notification.Builder(this, CHANNEL).setSmallIcon(android.R.drawable.ic_lock_idle_lock)
                    .setContentTitle("Lumen lock screen aktif").setOngoing(true).build();
            if (Build.VERSION.SDK_INT >= 34) startForeground(7, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            else startForeground(7, n);
        } catch (Throwable t) {
            android.util.Log.w("lumen-lock", "no foreground: " + t);
        }
        if (!enabled(this)) { stopSelf(); return START_NOT_STICKY; }
        if (rx == null) {
            rx = new BroadcastReceiver() {
                @Override public void onReceive(Context c, Intent i) {
                    if (!Intent.ACTION_SCREEN_OFF.equals(i.getAction()) || !enabled(c)) return;
                    try {
                        // Lumen is the home app, which Android lets start activities from the background.
                        // Funtouch also wants "Tampilkan jendela pop-up saat di latar belakang" allowed.
                        Intent a = new Intent().setClassName(c, "dev.voer.lumen.LockActivity")
                                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NO_ANIMATION | Intent.FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS);
                        c.startActivity(a);
                    } catch (Throwable t) {
                        android.util.Log.w("lumen-lock", "could not bring the lock screen up: " + t);
                    }
                }
            };
            registerReceiver(rx, new IntentFilter(Intent.ACTION_SCREEN_OFF));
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

    private static void apply(Context c, boolean on) {
        Intent i = new Intent(c, LockGuard.class);
        try {
            if (on) c.startForegroundService(i); else c.stopService(i);
        } catch (Throwable t) {
            android.util.Log.w("lumen-lock", "service: " + t);
        }
    }

    /** Called from Rust only when the user changes the setting. */
    public static void configure(Activity a, boolean on, boolean count) {
        prefs(a).edit().putBoolean("on", on).putBoolean("count", count).apply();
        apply(a.getApplicationContext(), on);
    }

    /** LumenActivity start: re-arm the service a few seconds later if the setting is on (Funtouch may have killed it). */
    static void ensureLater(final Activity a) {
        try {
            final Context app = a.getApplicationContext();
            new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(new Runnable() {
                @Override public void run() {
                    try { if (enabled(app)) apply(app, true); } catch (Throwable ignored) {}
                }
            }, 4000);
        } catch (Throwable ignored) {}
    }
}
