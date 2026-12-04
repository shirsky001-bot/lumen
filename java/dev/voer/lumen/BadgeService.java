package dev.voer.lumen;

import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;

import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/** Counts the notifications of every app so the launcher can show badges. Needs the user's permission. */
public final class BadgeService extends NotificationListenerService {
    static final Map<String, Integer> counts = new ConcurrentHashMap<>();
    /** The connected listener, for Lumen's notification panel (Panel.java). Null while not allowed / disconnected. */
    static volatile BadgeService instance;
    static volatile int version = 0;
    /** The native panel / lock screen (Kotlin) listen here while they show; called on the main thread. */
    static volatile Runnable listener;

    private static void changed() {
        Runnable r = listener;
        if (r != null) try { r.run(); } catch (Throwable ignored) {}
    }

    private void recount() {
        try {
            Map<String, Integer> now = new HashMap<>();
            StatusBarNotification[] all = getActiveNotifications();
            if (all != null) {
                for (StatusBarNotification n : all) {
                    if (n.isOngoing() || (n.getNotification().flags & android.app.Notification.FLAG_GROUP_SUMMARY) != 0) continue;
                    now.merge(n.getPackageName(), 1, Integer::sum);
                }
            }
            counts.clear();
            counts.putAll(now);
            version++;
        } catch (Throwable ignored) {}
    }

    @Override public void onListenerConnected() { instance = this; recount(); changed(); }
    @Override public void onNotificationPosted(StatusBarNotification sbn) { recount(); changed(); }
    @Override public void onNotificationRemoved(StatusBarNotification sbn) { recount(); changed(); }
    @Override public void onListenerDisconnected() { instance = null; counts.clear(); version++; changed(); }
}
