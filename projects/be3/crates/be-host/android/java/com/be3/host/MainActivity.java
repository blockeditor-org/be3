package com.be3.host;

import android.app.AlertDialog;
import android.content.ComponentName;
import android.content.Intent;
import android.os.Build;
import android.os.Bundle;
import com.be3.beui.BeuiActivity;
import java.util.List;

public final class MainActivity extends BeuiActivity {
    static native void nativePressed(String opens);

    static native void nativePushChanged();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        openPressed(getIntent());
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
     * with the distributor, asking which when several are installed and none was chosen. Each is
     * asked in `front`, the window the person is in. Called by be-host on its own thread.
     */
    void pushEnable(BeuiActivity front, String vapid) {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT < 33 || Push.mayNotify(this)) {
                register(front, vapid);
                return;
            }
            Push.markAsked(this);
            front.askPermission("android.permission.POST_NOTIFICATIONS", by -> {
                if (Push.mayNotify(this)) {
                    register(by, vapid);
                } else {
                    nativePushChanged();
                }
            });
        });
    }

    /** Registers with the chosen distributor, or asks in `front` which one with a plain chooser. */
    private void register(BeuiActivity front, String vapid) {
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
        new AlertDialog.Builder(front)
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
}
