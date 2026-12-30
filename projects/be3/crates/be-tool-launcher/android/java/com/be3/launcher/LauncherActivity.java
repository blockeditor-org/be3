package com.be3.launcher;

import android.app.PendingIntent;
import android.content.Intent;
import android.content.IntentSender;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import com.be3.beui.BeuiActivity;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.MessageDigest;
import java.util.concurrent.atomic.AtomicInteger;

public final class LauncherActivity extends BeuiActivity {
    private static final int COPY_BUFFER_BYTES = 64 * 1024;

    /** Whether the launcher runs in this process, whichever activity shows it. */
    static volatile boolean runs;
    /** The activity that is seen: Android lets no other start one. */
    static volatile LauncherActivity seen;

    private static final AtomicInteger removals = new AtomicInteger();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        runs = true;
    }

    @Override
    protected void onStart() {
        seen = this;
        super.onStart();
    }

    @Override
    protected void onStop() {
        if (seen == this) seen = null;
        super.onStop();
    }

    // The launcher calls these from its own threads.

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

    /**
     * Has Android install `apk`, which has to be `name` and signed with the certificate that hashes to
     * `certificate`, or as the launcher is where that is empty, in place of what it was asked to
     * install before.
     */
    public String install(String apk, String name, String certificate) {
        PackageInstaller installer = getPackageManager().getPackageInstaller();
        abandonSessions(installer);
        try {
            checkSigner(apk, name, certificate);
            installPackage(installer, new File(apk), name);
            return null;
        } catch (Exception error) {
            abandonSessions(installer);
            return "Could not install it: " + error.getMessage();
        }
    }

    /** Has Android remove `name`, with its data. */
    public String uninstall(String name) {
        try {
            int removal = -removals.incrementAndGet();
            nativeAsked(removal);
            getPackageManager().getPackageInstaller().uninstall(name, answer(removal));
            return null;
        } catch (Exception error) {
            return "Could not remove it: " + error;
        }
    }

    String start(Intent intent) {
        try {
            startActivity(intent);
            return null;
        } catch (Exception error) {
            return "Could not open it: " + error;
        }
    }

    private static void abandonSessions(PackageInstaller installer) {
        for (PackageInstaller.SessionInfo session : installer.getMySessions()) {
            try {
                installer.abandonSession(session.getSessionId());
            } catch (SecurityException finished) {
                // Android let go of it meanwhile.
            }
        }
    }

    // Android 9 reads no SigningInfo from a file, so this asks for what every version reads.
    @SuppressWarnings("deprecation")
    private void checkSigner(String apk, String name, String certificate) throws Exception {
        PackageManager packages = getPackageManager();
        PackageInfo found = packages.getPackageArchiveInfo(apk, PackageManager.GET_SIGNATURES);
        if (found == null) throw new IOException("Android cannot read it.");
        if (!name.equals(found.packageName)) throw new IOException("It is " + found.packageName + ".");
        if (certificate.isEmpty()) {
            certificate = hash(packages.getPackageInfo(getPackageName(), PackageManager.GET_SIGNATURES));
        }
        if (!certificate.equals(hash(found))) throw new IOException("It is signed with another key.");
    }

    @SuppressWarnings("deprecation")
    private static String hash(PackageInfo signed) throws Exception {
        if (signed.signatures == null || signed.signatures.length != 1) return null;
        StringBuilder hex = new StringBuilder();
        for (byte part : MessageDigest.getInstance("SHA-256").digest(signed.signatures[0].toByteArray())) {
            hex.append(String.format("%02x", part));
        }
        return hex.toString();
    }

    private void installPackage(PackageInstaller installer, File apk, String name) throws Exception {
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(name);
        int id = installer.createSession(params);
        try (PackageInstaller.Session session = installer.openSession(id)) {
            try (InputStream in = new FileInputStream(apk);
                    OutputStream out = session.openWrite("package.apk", 0, apk.length())) {
                byte[] buffer = new byte[COPY_BUFFER_BYTES];
                int read;
                while ((read = in.read(buffer)) != -1) out.write(buffer, 0, read);
                session.fsync(out);
            }
            nativeAsked(id);
            session.commit(answer(id));
        }
    }

    /**
     * What Android answers through. It fills in what came of it, so the intent is mutable, and names
     * its receiver.
     */
    private IntentSender answer(int asked) {
        Intent answer = new Intent(this, InstallerAnswer.class).putExtra(InstallerAnswer.ASKED, asked);
        return PendingIntent.getBroadcast(this, asked, answer,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE).getIntentSender();
    }

    private static native void nativeAsked(int asked);

    static native void nativeUnasked(int asked);

    static native void nativeAnswered(int asked, boolean done, String error);
}
