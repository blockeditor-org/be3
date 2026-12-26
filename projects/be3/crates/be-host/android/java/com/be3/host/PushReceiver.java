package com.be3.host;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.res.AssetManager;

/**
 * Takes the UnifiedPush distributor's broadcasts, with or without the activity: Android starts
 * the app's process for one when it is closed. A push is opened by be-host's library
 * (`android_push.rs`), which works from the files directory and the APK's assets, on a thread of
 * its own while the broadcast is held open (`goAsync`).
 */
public final class PushReceiver extends BroadcastReceiver {
    static {
        System.loadLibrary("be_host");
    }

    static native void nativeNewEndpoint(AssetManager assets, String files, String endpoint);

    static native void nativeUnregistered(AssetManager assets, String files);

    /**
     * Has `opened` told what the push opens as. It returns once it was, or when the broadcast can be
     * held no longer: `opened` is told later then, as long as the process lives.
     */
    static native void nativeMessage(AssetManager assets, String files, byte[] body, Opened opened);

    /** Told once by be-host's library, on a thread of its own. */
    interface Opened {
        /** The notification's title, body and what pressing it opens (hex), or nulls to drop the push. */
        void opened(String title, String body, String opens);
    }

    /** Waits a little for what a push started to end, as the process may stop once it is finished. */
    static native void nativeSettle();

    @Override
    public void onReceive(Context context, Intent intent) {
        String action = intent.getAction();
        if (action == null || !Push.ours(context, intent)) return;
        // A receiver's own context is not to be used once its broadcast is done.
        Context app = context.getApplicationContext();
        String files = context.getFilesDir().getAbsolutePath();
        AssetManager assets = context.getAssets();
        PendingResult pending = goAsync();
        new Thread(() -> {
            try {
                switch (action) {
                    case Push.NEW_ENDPOINT: {
                        String endpoint = intent.getStringExtra("endpoint");
                        if (endpoint != null) nativeNewEndpoint(assets, files, endpoint);
                        break;
                    }
                    case Push.MESSAGE: {
                        byte[] body = intent.getByteArrayExtra("bytesMessage");
                        // Acknowledged only once it is dealt with: the distributor may send one
                        // that never was again (UnifiedPush's MESSAGE_ACK).
                        Opened opened = (title, text, opens) -> {
                            if (title != null) Push.show(app, title, text, opens);
                            Push.acknowledge(app, intent);
                        };
                        if (body != null) nativeMessage(assets, files, body, opened);
                        else opened.opened(null, null, null);
                        break;
                    }
                    case Push.UNREGISTERED:
                    case Push.REGISTRATION_FAILED:
                        Push.forget(context);
                        nativeUnregistered(assets, files);
                        break;
                    default:
                        break;
                }
                nativeSettle();
            } finally {
                pending.finish();
            }
        }, "be-push").start();
    }
}
