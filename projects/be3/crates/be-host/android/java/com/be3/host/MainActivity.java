package com.be3.host;

import android.app.AlertDialog;
import android.content.ComponentName;
import android.content.Intent;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.View;
import android.view.ViewTreeObserver;
import com.be3.beui.BeuiActivity;
import java.util.List;

public final class MainActivity extends BeuiActivity {
    private static final int NOTIFY_REQUEST = 0x8E33;

    /** The longest the splash is held for a root that shows nothing. */
    private static final long SPLASH_LIMIT_MS = 10_000;

    /**
     * Set once the root's first frame shows something (`rootShown`), which lets the splash go.
     * Static: be-host runs once a process, so an activity made again (a configuration change)
     * finds it set and holds no splash.
     */
    private static volatile boolean rootShown;

    /**
     * When the hold ends whatever the root shows, on the uptime clock: once a process, as
     * `rootShown` is, so an activity made again holds no longer. 0 before the first.
     */
    private static long splashUntil;

    private String pendingVapid;
    private boolean registerWhenAnswered;

    static native void nativePressed(String opens);

    static native void nativePushChanged();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        keepSplashUntilRootShown();
        openPressed(getIntent());
    }

    /**
     * Keeps the system's splash screen (Android 12 on) up until the root's first frame shows
     * something, or for SPLASH_LIMIT_MS: the window draws nothing before then, which the splash
     * stays over. A draw refused is tried again on the next vsync, so whichever activity is
     * current sees `rootShown` set.
     */
    private void keepSplashUntilRootShown() {
        if (Build.VERSION.SDK_INT < 31 || rootShown) return;
        if (splashUntil == 0) splashUntil = SystemClock.uptimeMillis() + SPLASH_LIMIT_MS;
        View content = findViewById(android.R.id.content);
        content.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener() {
            @Override
            public boolean onPreDraw() {
                if (!rootShown && SystemClock.uptimeMillis() < splashUntil) return false;
                content.getViewTreeObserver().removeOnPreDrawListener(this);
                return true;
            }
        });
    }

    /** The root's first frame shows something; called by be-host on its thread. */
    void rootShown() {
        rootShown = true;
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        openPressed(intent);
    }

    /**
     * A pressed notification hands the root what it opens (`android_push`'s `nativePressed`). Only
     * an intent through the alias, which no other app may start, is a pressed notification.
     */
    private void openPressed(Intent intent) {
        if (intent == null) return;
        ComponentName component = intent.getComponent();
        if (component == null || !Push.OPEN_ALIAS.equals(component.getClassName())) return;
        String opens = intent.getStringExtra(Push.EXTRA_OPENS);
        if (opens != null) nativePressed(opens);
    }

    /** Whether pushes show here, as `Push.state` answers; called by be-host on its thread. */
    int pushState() {
        return Push.state(this);
    }

    /**
     * Turns pushes on: asks for the permission to notify where Android needs it, then registers
     * with the distributor, asking which when several are installed and none was chosen.
     * Called by be-host on its own thread.
     */
    void pushEnable(String vapid) {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT >= 33 && !Push.mayNotify(this)) {
                pendingVapid = vapid;
                registerWhenAnswered = true;
                Push.markAsked(this);
                requestPermissions(new String[] { "android.permission.POST_NOTIFICATIONS" }, NOTIFY_REQUEST);
                return;
            }
            register(vapid);
        });
    }

    /** Registers with the chosen distributor, or asks which one with a plain chooser. */
    private void register(String vapid) {
        String chosen = Push.chosenDistributor(this);
        if (chosen != null) {
            Push.register(this, chosen, vapid);
            nativePushChanged();
            return;
        }
        List<String> installed = Push.distributors(this);
        if (installed.isEmpty()) {
            nativePushChanged();
            return;
        }
        String[] labels = new String[installed.size()];
        for (int at = 0; at < labels.length; at++) labels[at] = Push.label(this, installed.get(at));
        new AlertDialog.Builder(this)
                .setTitle("Receive notifications through")
                .setItems(labels, (dialog, which) -> {
                    Push.register(this, installed.get(which), vapid);
                    nativePushChanged();
                })
                .setOnCancelListener(dialog -> nativePushChanged())
                .show();
    }

    void pushDisable() {
        Push.unregister(this);
        nativePushChanged();
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        if (request != NOTIFY_REQUEST) return;
        boolean register = registerWhenAnswered && Push.mayNotify(this);
        String vapid = pendingVapid;
        registerWhenAnswered = false;
        pendingVapid = null;
        if (register) {
            register(vapid);
        } else {
            nativePushChanged();
        }
    }
}
