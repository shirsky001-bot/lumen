package dev.voer.lumen;

import android.app.Activity;
import android.app.Notification;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraManager;
import android.os.Build;
import android.service.notification.StatusBarNotification;

/**
 * Lumen's own notification panel and its quick actions. The notifications come from BadgeService (the notification
 * listener the user already allows for badges); nothing here needs root or a new permission.
 */
public final class Panel {
    private static boolean torchOn = false;
    /** set by PanelActivity.onCreate; Glue.openPanel checks it 1.5 s after starting it */
    static volatile boolean started = false;

    private static String clean(CharSequence s) {
        if (s == null) return "";
        return s.toString().replace('\t', ' ').replace('\n', ' ').replace('\r', ' ');
    }

    /** One line per notification: key, package, title, text, posted time (ms), clearable (1/0). Newest first. */
    public static String list() {
        BadgeService s = BadgeService.instance;
        if (s == null) return "";
        StringBuilder sb = new StringBuilder();
        try {
            StatusBarNotification[] all = s.getActiveNotifications();
            if (all == null) return "";
            java.util.Arrays.sort(all, (a, b) -> Long.compare(b.getPostTime(), a.getPostTime()));
            for (StatusBarNotification n : all) {
                Notification no = n.getNotification();
                if ((no.flags & Notification.FLAG_GROUP_SUMMARY) != 0) continue;
                CharSequence title = no.extras != null ? no.extras.getCharSequence(Notification.EXTRA_TITLE) : null;
                CharSequence text = no.extras != null ? no.extras.getCharSequence(Notification.EXTRA_TEXT) : null;
                if (title == null && text == null) continue;
                sb.append(clean(n.getKey())).append('\t').append(n.getPackageName()).append('\t').append(clean(title)).append('\t')
                        .append(clean(text)).append('\t').append(n.getPostTime()).append('\t').append(n.isClearable() ? '1' : '0').append('\n');
            }
        } catch (Throwable ignored) {}
        return sb.toString();
    }

    /** Bumped on every posted/removed notification, so Rust only re-reads the list when it changed. */
    public static int version() { return BadgeService.version; }

    private static StatusBarNotification find(String key) {
        BadgeService s = BadgeService.instance;
        if (s == null) return null;
        try {
            StatusBarNotification[] all = s.getActiveNotifications();
            if (all != null) for (StatusBarNotification n : all) if (n.getKey().equals(key)) return n;
        } catch (Throwable ignored) {}
        return null;
    }

    /** Sends the notification's contentIntent (what tapping it in the system shade does). */
    public static boolean open(String key) {
        StatusBarNotification n = find(key);
        if (n == null) return false;
        PendingIntent pi = n.getNotification().contentIntent;
        if (pi == null) return false;
        try {
            if (Build.VERSION.SDK_INT >= 34) {
                android.app.ActivityOptions o = android.app.ActivityOptions.makeBasic();
                o.setPendingIntentBackgroundActivityStartMode(android.app.ActivityOptions.MODE_BACKGROUND_ACTIVITY_START_ALLOWED);
                pi.send(null, 0, null, null, null, null, o.toBundle());
            } else {
                pi.send();
            }
        } catch (Throwable t) {
            return false;
        }
        if ((n.getNotification().flags & Notification.FLAG_AUTO_CANCEL) != 0) dismiss(key);
        return true;
    }

    public static void dismiss(String key) {
        BadgeService s = BadgeService.instance;
        if (s == null) return;
        try { s.cancelNotification(key); } catch (Throwable ignored) {}
    }

    public static void dismissAll() {
        BadgeService s = BadgeService.instance;
        if (s == null) return;
        try { s.cancelAllNotifications(); } catch (Throwable ignored) {}
    }

    /** Flips the flashlight. CameraManager.setTorchMode needs no CAMERA permission. Returns the new state. */
    public static boolean torch(Context a) {
        try {
            CameraManager cm = (CameraManager) a.getSystemService(Context.CAMERA_SERVICE);
            for (String id : cm.getCameraIdList()) {
                Boolean flash = cm.getCameraCharacteristics(id).get(CameraCharacteristics.FLASH_INFO_AVAILABLE);
                if (flash != null && flash) {
                    cm.setTorchMode(id, !torchOn);
                    torchOn = !torchOn;
                    return torchOn;
                }
            }
        } catch (Throwable ignored) {}
        return torchOn;
    }

    public static boolean torchState() { return torchOn; }

    /** 0 Wi-Fi, 1 Bluetooth, 2 internet panel, 3 settings. Panels (Android 10+) float over Lumen; else the full page. */
    public static void openSettings(Context a, int which) {
        String action;
        switch (which) {
            case 0: action = Build.VERSION.SDK_INT >= 29 ? android.provider.Settings.Panel.ACTION_WIFI : android.provider.Settings.ACTION_WIFI_SETTINGS; break;
            case 1: action = android.provider.Settings.ACTION_BLUETOOTH_SETTINGS; break;
            case 2: action = Build.VERSION.SDK_INT >= 29 ? android.provider.Settings.Panel.ACTION_INTERNET_CONNECTIVITY : android.provider.Settings.ACTION_WIRELESS_SETTINGS; break;
            default: action = android.provider.Settings.ACTION_SETTINGS;
        }
        try {
            a.startActivity(new Intent(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (Throwable t) {
            try { a.startActivity(new Intent(android.provider.Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); } catch (Throwable ignored) {}
        }
    }

    /** The system's own notification shade ("Panel sistem"). */
    @SuppressWarnings({"JavaReflectionMemberAccess", "WrongConstant"})
    public static void expandSystem(Context c) {
        try {
            Object sb = c.getSystemService("statusbar");
            if (sb != null) sb.getClass().getMethod("expandNotificationsPanel").invoke(sb);
        } catch (Throwable ignored) {}
    }
}
