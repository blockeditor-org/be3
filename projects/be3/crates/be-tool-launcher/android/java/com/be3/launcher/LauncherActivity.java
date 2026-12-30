package com.be3.launcher;

import android.app.PendingIntent;
import android.content.Intent;
import android.content.IntentSender;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.net.Uri;
import com.be3.beui.BeuiActivity;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;

public final class LauncherActivity extends BeuiActivity {
    private static final String ANSWERED = "com.be3.launcher.ANSWERED";
    private static final int COPY_BUFFER_BYTES = 64 * 1024;

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (!ANSWERED.equals(intent.getAction())) return;
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirm != null) startActivity(confirm);
        } else if (status == PackageInstaller.STATUS_SUCCESS) {
            nativeAnswered(true, null);
        } else if (status == PackageInstaller.STATUS_FAILURE_ABORTED) {
            nativeAnswered(false, null);
        } else {
            nativeAnswered(false, String.valueOf(intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)));
        }
    }

    // The launcher calls these from its own threads, each with one text.

    public String apk(String name) {
        try {
            return getPackageManager().getApplicationInfo(name, 0).sourceDir;
        } catch (PackageManager.NameNotFoundException absent) {
            return null;
        }
    }

    /** The rest answer null, or what went wrong. */
    public String open(String name) {
        Intent intent = getPackageManager().getLaunchIntentForPackage(name);
        if (intent == null) return "The app is not installed.";
        return start(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    public String openUrl(String url) {
        return start(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
    }

    public String install(String apk) {
        try {
            installPackage(new File(apk));
            return null;
        } catch (Exception error) {
            return "Could not install it: " + error;
        }
    }

    private String start(Intent intent) {
        try {
            startActivity(intent);
            return null;
        } catch (Exception error) {
            return "Could not open it: " + error;
        }
    }

    private void installPackage(File apk) throws Exception {
        PackageInstaller installer = getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        int id = installer.createSession(params);
        try (PackageInstaller.Session session = installer.openSession(id)) {
            try (InputStream in = new FileInputStream(apk);
                    OutputStream out = session.openWrite("package.apk", 0, apk.length())) {
                byte[] buffer = new byte[COPY_BUFFER_BYTES];
                int read;
                while ((read = in.read(buffer)) != -1) out.write(buffer, 0, read);
                session.fsync(out);
            }
            session.commit(answer());
        }
    }

    private IntentSender answer() {
        Intent intent = new Intent(this, LauncherActivity.class).setAction(ANSWERED);
        PendingIntent pending = PendingIntent.getActivity(this, 0, intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE);
        return pending.getIntentSender();
    }

    private static native void nativeAnswered(boolean installed, String error);
}
