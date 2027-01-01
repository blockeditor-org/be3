package com.be3.beui;

import android.app.Activity;
import android.content.ClipData;
import android.content.ComponentName;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewTreeObserver;
import android.view.Window;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.webkit.MimeTypeMap;
import android.window.BackEvent;
import android.window.OnBackAnimationCallback;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Locale;

public class BeuiActivity extends Activity {
    private static final String LIBRARY_NAME = "android.app.lib_name";
    /**
     * The activity-alias a notification of the program's own starts it through, which its manifest
     * names for its activity and does not export: no other app can start it, as it can the activity.
     */
    public static final String OPEN_NOTIFICATION = "com.be3.beui.OpenNotification";
    /** What a notification opens, text of the program's own. */
    public static final String EXTRA_OPENS = "com.be3.beui.OPENS";
    static final int BACK_STARTED = 0;
    static final int BACK_PROGRESSED = 1;
    static final int BACK_CANCELLED = 2;
    static final int BACK_INVOKED = 3;
    static final int LIFECYCLE_BACKGROUND = 0;
    static final int LIFECYCLE_FOREGROUND = 1;
    static final int LIFECYCLE_NETWORK_CHANGED = 2;
    private static final int PICK_FILE_REQUEST = 0x8E31;
    private static final int SAVE_FILE_REQUEST = 0x8E32;

    private static final int EDGE_TO_EDGE = View.SYSTEM_UI_FLAG_LAYOUT_STABLE
            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;

    /**
     * Set once a frame with something to see is on the window's surface (`BeuiView.reveal`).
     * Static: a program runs once a process, so an activity made again (a configuration change)
     * finds it set.
     */
    static volatile boolean revealed;

    private boolean backHandled;
    private Object backCallback;
    private boolean goingBack;
    /**
     * What the dialogs that are open are for. Static, as `revealed`: whichever activity is current
     * as one closes hears of it, which another than the one that opened it may be.
     */
    private static long picking;
    private static long saving;
    private static byte[] savingData;
    private ConnectivityManager.NetworkCallback networkCallback;

    protected void loadNativeLibrary() {
        try {
            ActivityInfo info = getPackageManager()
                    .getActivityInfo(getComponentName(), PackageManager.GET_META_DATA);
            System.loadLibrary(info.metaData.getString(LIBRARY_NAME));
        } catch (PackageManager.NameNotFoundException error) {
            throw new IllegalStateException(error);
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        loadNativeLibrary();
        super.onCreate(state);
        Window window = getWindow();
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
                | WindowManager.LayoutParams.SOFT_INPUT_STATE_HIDDEN);
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
        } else {
            window.getDecorView().setSystemUiVisibility(EDGE_TO_EDGE);
        }
        BeuiView view = new BeuiView(this);
        setContentView(new BeuiView.Host(this, view));
        keepUnseen();
        view.requestFocus();
        BeuiView.nativeCreate(this, view, getAssets(), getFilesDir().getAbsolutePath());
        watchNetwork();
        // An activity made again, and one brought back from Recents, still has what opened it then.
        boolean again = (getIntent().getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0;
        if (state == null && !again) opened(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        opened(intent);
    }

    /** Hands the program the link, the file or the notification of its own it is opened with. */
    private void opened(Intent intent) {
        ComponentName through = intent.getComponent();
        if (through != null && OPEN_NOTIFICATION.equals(through.getClassName())) {
            String opens = intent.getStringExtra(EXTRA_OPENS);
            if (opens != null) BeuiView.nativeOpened(true, opens, -1);
            return;
        }
        Uri uri = Intent.ACTION_VIEW.equals(intent.getAction()) ? intent.getData() : null;
        if (uri == null) return;
        if (ContentResolver.SCHEME_CONTENT.equals(uri.getScheme())) {
            new Thread(() -> {
                try {
                    int file = openFile(uri);
                    BeuiView.nativeOpened(false, fileName(uri), file);
                } catch (Throwable error) {
                    runOnUiThread(() -> notice("Could not read the file: " + error));
                }
            }, "beui-file-opener").start();
        } else if (!ContentResolver.SCHEME_FILE.equals(uri.getScheme())) {
            // Not a path: any app may name one, of a file that this one alone may read.
            BeuiView.nativeOpened(false, uri.toString(), -1);
        }
    }

    /**
     * Keeps the window from being drawn, so what the system shows as it starts (a splash screen
     * from Android 12 on) stays over it, until the program has something to show in it
     * (`revealed`), however long that takes. A draw refused is tried again on the next vsync, so
     * whichever activity is current sees it set.
     *
     * Holding back `drawingFinished` (`BeuiView.surfaceRedrawNeededAsync`) isn't enough: from
     * Android 14 on the system waits a second for it, then shows the surface with nothing on it.
     */
    private void keepUnseen() {
        if (revealed) return;
        View content = findViewById(android.R.id.content);
        content.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener() {
            @Override
            public boolean onPreDraw() {
                if (!revealed) return false;
                content.getViewTreeObserver().removeOnPreDrawListener(this);
                return true;
            }
        });
    }

    private void watchNetwork() {
        if (Build.VERSION.SDK_INT < 24) return;
        ConnectivityManager connectivity = getSystemService(ConnectivityManager.class);
        if (connectivity == null) return;
        ConnectivityManager.NetworkCallback callback = new ConnectivityManager.NetworkCallback() {
            @Override
            public void onAvailable(Network network) {
                BeuiView.nativeLifecycle(LIFECYCLE_NETWORK_CHANGED);
            }
        };
        try {
            connectivity.registerDefaultNetworkCallback(callback);
            networkCallback = callback;
        } catch (RuntimeException error) {
            networkCallback = null;
        }
    }

    @Override
    protected void onPause() {
        // What is under way is over, as it is for beui, whether Android says so or not.
        endBack();
        super.onPause();
    }

    @Override
    protected void onStop() {
        BeuiView.nativeLifecycle(LIFECYCLE_BACKGROUND);
        super.onStop();
    }

    @Override
    protected void onStart() {
        super.onStart();
        BeuiView.nativeLifecycle(LIFECYCLE_FOREGROUND);
    }

    void setLightBars(boolean light) {
        Window window = getWindow();
        if (Build.VERSION.SDK_INT >= 30) {
            int bars = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                    | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            window.getInsetsController().setSystemBarsAppearance(light ? bars : 0, bars);
            return;
        }
        int flags = EDGE_TO_EDGE;
        if (light && Build.VERSION.SDK_INT >= 23) flags |= View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
        if (light && Build.VERSION.SDK_INT >= 26) flags |= View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
        window.getDecorView().setSystemUiVisibility(flags);
    }

    void setBackHandled(boolean handled) {
        backHandled = handled;
        registerBack();
    }

    // Not while a gesture is under way: Android gives the rest of it to nobody once the callback
    // it started with is gone.
    private void registerBack() {
        if (Build.VERSION.SDK_INT < 33 || goingBack) return;
        if (backHandled == (backCallback != null)) return;
        if (backHandled) {
            backCallback = Back.register(this);
        } else {
            Back.unregister(this, backCallback);
            backCallback = null;
        }
    }

    private void endBack() {
        goingBack = false;
        registerBack();
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK && backHandled) {
            if (event.getAction() == KeyEvent.ACTION_UP && !event.isCanceled()) {
                BeuiView.nativeBack(BACK_INVOKED, 1f, 0);
            }
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        BeuiView.nativeFocus(focused);
    }

    @Override
    protected void onDestroy() {
        if (networkCallback != null) {
            ConnectivityManager connectivity = getSystemService(ConnectivityManager.class);
            if (connectivity != null) connectivity.unregisterNetworkCallback(networkCallback);
            networkCallback = null;
        }
        super.onDestroy();
    }

    void pickFile(long id, String mimeTypes) {
        if (picking != 0) BeuiView.nativeFilePicked(picking, null, -1, null);
        picking = id;
        String[] types = mimeTypes.isEmpty() ? new String[0] : mimeTypes.split(",");
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(types.length == 1 ? types[0] : "*/*");
        if (types.length > 1) intent.putExtra(Intent.EXTRA_MIME_TYPES, types);
        try {
            startActivityForResult(intent, PICK_FILE_REQUEST);
        } catch (Exception error) {
            picking = 0;
            BeuiView.nativeFilePicked(id, null, -1, "No app is available to choose a file");
        }
    }

    /** Reads the image at `uri`, which a paste brings, as `id`. */
    public void readImage(long id, Uri uri) {
        BeuiImages.read(this, uri, png -> BeuiView.nativeImageRead(id, png));
    }

    /** The first image of what was copied, the one a paste brings, if there is any. */
    public Uri imageOf(ClipData clip) {
        if (!clip.getDescription().hasMimeType("image/*")) return null;
        for (int at = 0; at < clip.getItemCount(); at++) {
            Uri uri = clip.getItemAt(at).getUri();
            String type = uri == null ? null : getContentResolver().getType(uri);
            if (type != null && type.startsWith("image/")) return uri;
        }
        return null;
    }

    public void notice(String text) {
        BeuiImages.say(this, text);
    }

    void saveFile(long id, String name, String mimeType, byte[] data) {
        if (saving != 0) BeuiView.nativeFileSaved(saving, false, null);
        saving = id;
        savingData = data;
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(mimeType.isEmpty() ? "application/octet-stream" : mimeType);
        intent.putExtra(Intent.EXTRA_TITLE, name);
        try {
            startActivityForResult(intent, SAVE_FILE_REQUEST);
        } catch (Exception error) {
            saving = 0;
            savingData = null;
            BeuiView.nativeFileSaved(id, false, "No app is available to save a file");
        }
    }

    private void finishSaving(int result, Intent data) {
        long id = saving;
        byte[] bytes = savingData;
        saving = 0;
        savingData = null;
        if (id == 0) return;
        Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
        if (uri == null || bytes == null) {
            BeuiView.nativeFileSaved(id, false, null);
            return;
        }
        new Thread(() -> {
            try (OutputStream stream = getContentResolver().openOutputStream(uri)) {
                if (stream == null) throw new IllegalStateException("it could not be opened");
                stream.write(bytes);
                BeuiView.nativeFileSaved(id, true, null);
            } catch (Throwable error) {
                BeuiView.nativeFileSaved(id, false, "Could not save the file: " + error);
            }
        }, "beui-file-saver").start();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request == SAVE_FILE_REQUEST) {
            finishSaving(result, data);
            return;
        }
        if (request != PICK_FILE_REQUEST) {
            super.onActivityResult(request, result, data);
            return;
        }
        long id = picking;
        picking = 0;
        if (id == 0) return;
        Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
        if (uri == null) {
            BeuiView.nativeFilePicked(id, null, -1, null);
            return;
        }
        new Thread(() -> {
            try {
                int file = openFile(uri);
                BeuiView.nativeFilePicked(id, fileName(uri), file, null);
            } catch (Throwable error) {
                BeuiView.nativeFilePicked(id, null, -1, "Could not read the chosen file: " + error);
            }
        }, "beui-file-picker").start();
    }

    /**
     * Opens `uri` for the program, which reads it a range at a time, so a large file is never held
     * whole.
     */
    private int openFile(Uri uri) throws IOException {
        ParcelFileDescriptor file = getContentResolver().openFileDescriptor(uri, "r");
        if (file == null) throw new IllegalStateException("it could not be opened");
        if (file.getStatSize() < 0) file = copied(file);
        return file.detachFd();
    }

    /**
     * What a provider sends through a pipe, as one does a file it has yet to download, has no size
     * and is read once from its start: a copy of it, which goes as whoever reads it closes it.
     */
    private ParcelFileDescriptor copied(ParcelFileDescriptor pipe) throws IOException {
        File copy = File.createTempFile("picked", null, getCacheDir());
        try (InputStream from = new ParcelFileDescriptor.AutoCloseInputStream(pipe);
                OutputStream to = new FileOutputStream(copy)) {
            byte[] some = new byte[1 << 16];
            for (int count; (count = from.read(some)) >= 0; ) to.write(some, 0, count);
            pipe.checkError();
            return ParcelFileDescriptor.open(copy, ParcelFileDescriptor.MODE_READ_ONLY);
        } finally {
            copy.delete();
        }
    }

    /**
     * Its display name, which a provider may give without an extension, or with a dot in it that
     * begins none: then with the one of the type it says the file is, as what takes the file goes
     * by its name.
     */
    private String fileName(Uri uri) {
        String name = displayName(uri);
        String type = getContentResolver().getType(uri);
        // A file of a type nobody knows would be called .bin.
        boolean typed = type != null && !type.equals("application/octet-stream");
        MimeTypeMap types = MimeTypeMap.getSingleton();
        // One Android has no type for, such as .rs, is an extension still, but no number is.
        String end = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        boolean ends = name.contains(".") && (types.hasExtension(end) || end.matches("[a-z]\\w*"));
        if (name.isEmpty() || !typed || ends) return name;
        String extension = types.getExtensionFromMimeType(type);
        return extension == null ? name : name + "." + extension;
    }

    private String displayName(Uri uri) {
        String[] columns = { OpenableColumns.DISPLAY_NAME };
        try (Cursor cursor = getContentResolver().query(uri, columns, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) {
                // By its name, as some providers answer with more columns than asked for.
                String name = cursor.getString(cursor.getColumnIndexOrThrow(columns[0]));
                if (name != null && !name.isEmpty()) return name;
            }
        } catch (Exception ignored) {}
        String path = uri.getLastPathSegment();
        return path == null ? "" : path.substring(path.lastIndexOf('/') + 1);
    }

    private static final class Back {
        static Object register(BeuiActivity activity) {
            OnBackInvokedCallback callback = Build.VERSION.SDK_INT >= 34
                    ? new Animated(activity)
                    : () -> BeuiView.nativeBack(BACK_INVOKED, 1f, 0);
            activity.getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback);
            return callback;
        }

        static void unregister(Activity activity, Object callback) {
            if (callback == null) return;
            activity.getOnBackInvokedDispatcher()
                    .unregisterOnBackInvokedCallback((OnBackInvokedCallback) callback);
        }
    }

    private static final class Animated implements OnBackAnimationCallback {
        private final BeuiActivity activity;

        Animated(BeuiActivity activity) {
            this.activity = activity;
        }

        @Override
        public void onBackStarted(BackEvent event) {
            activity.goingBack = true;
            BeuiView.nativeBack(BACK_STARTED, event.getProgress(), event.getSwipeEdge());
        }

        @Override
        public void onBackProgressed(BackEvent event) {
            BeuiView.nativeBack(BACK_PROGRESSED, event.getProgress(), event.getSwipeEdge());
        }

        @Override
        public void onBackCancelled() {
            BeuiView.nativeBack(BACK_CANCELLED, 0f, 0);
            activity.endBack();
        }

        @Override
        public void onBackInvoked() {
            BeuiView.nativeBack(BACK_INVOKED, 1f, 0);
            activity.endBack();
        }
    }
}
