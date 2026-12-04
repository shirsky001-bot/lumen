package dev.voer.lumen;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * After a restart or an update: start the lock screen service again, but only when the user turned the Lumen lock
 * screen on. It does nothing else. Declaring it also makes Funtouch list Lumen under Autostart (i Manager).
 */
public final class BootReceiver extends BroadcastReceiver {
    @Override public void onReceive(Context c, Intent i) {
        try {
            String a = i == null ? null : i.getAction();
            if (!Intent.ACTION_BOOT_COMPLETED.equals(a) && !"android.intent.action.QUICKBOOT_POWERON".equals(a)
                    && !Intent.ACTION_MY_PACKAGE_REPLACED.equals(a)) return;
            if (LockGuard.enabled(c)) LockGuard.apply(c.getApplicationContext(), true);
        } catch (Throwable t) {
            android.util.Log.w("lumen-boot", "re-arm failed: " + t);
        }
    }
}
