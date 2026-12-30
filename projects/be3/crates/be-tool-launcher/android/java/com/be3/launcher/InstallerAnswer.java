package com.be3.launcher;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

/**
 * Hears what comes of asking Android to install or remove an app. It is not exported, so only Android, which the launcher
 * gives the intent to, reaches it, and it may start what Android asks the person with.
 */
public final class InstallerAnswer extends BroadcastReceiver {
    /** The extra that says which question it is about. */
    static final String ASKED = "asked";

    @Override
    public void onReceive(Context context, Intent intent) {
        // Android started this process only to say this: the launcher that had asked is gone.
        if (!LauncherActivity.runs) return;
        int asked = intent.getIntExtra(ASKED, 0);
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        switch (status) {
            case PackageInstaller.STATUS_PENDING_USER_ACTION:
                LauncherActivity launcher = LauncherActivity.seen;
                if (launcher == null) {
                    LauncherActivity.nativeUnasked(asked);
                    break;
                }
                Intent question = intent.getParcelableExtra(Intent.EXTRA_INTENT);
                String error = question == null ? "It asked nothing." : launcher.start(question);
                if (error != null) LauncherActivity.nativeAnswered(asked, false, error);
                break;
            case PackageInstaller.STATUS_SUCCESS:
                LauncherActivity.nativeAnswered(asked, true, null);
                break;
            case PackageInstaller.STATUS_FAILURE_ABORTED:
                LauncherActivity.nativeAnswered(asked, false, null);
                break;
            default:
                LauncherActivity.nativeAnswered(asked, false,
                        String.valueOf(intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)));
        }
    }
}
