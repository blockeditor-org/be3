package com.be3.beui;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.ClipData;
import android.content.ComponentName;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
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
import java.nio.ByteBuffer;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Shows one window of the program's: the main one, or, as a `BeuiWindow`, one the program opened
 * beside it. The program runs once a process, whichever activities show it.
 */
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
    private static final int PERMISSION_REQUEST = 0x8E33;
    private static final long MAIN_WINDOW = 0;
    /** What the data of an intent that shows a window beside the main one is called. */
    private static final String WINDOW_SCHEME = "beui-window";

    private static final int EDGE_TO_EDGE = View.SYSTEM_UI_FLAG_LAYOUT_STABLE
            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;

    /**
     * What stays of a window while an activity that shows it is made again (a configuration change,
     * or memory the system took back).
     */
    static final class Kept {
        /** Set once a frame with something to see is on the window's surface (`BeuiView.reveal`). */
        volatile boolean revealed;
        /** The activity that shows it: the last one made, while one before it may have yet to end. */
        BeuiActivity by;
        /** The view whose surface beui draws the window into. */
        BeuiView drawn;
        /** What the dialogs that are open in its task are for. */
        private long picking;
        private long saving;
        private byte[] savingData;
    }

    /** The windows that are open, by their numbers. */
    private static final Map<Long, Kept> WINDOWS = new ConcurrentHashMap<>();
    /** Whether the program runs in this process. */
    private static boolean runs;
    /** How many activities there are, and how many of them show. */
    private static int alive;
    private static int showing;
    private static ConnectivityManager.NetworkCallback networkCallback;
    /** What waits on the permission asked for last. */
    private static Answered answered;

    /** The window it shows. */
    long window;
    Kept kept;
    /** Whether it shows nothing, as its window went with the process that had it. */
    private boolean stale;
    private boolean backHandled;
    private Object backCallback;
    private boolean goingBack;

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
        window = windowOf(getIntent());
        stale = window != MAIN_WINDOW && !runs;
        if (stale) {
            super.onCreate(state);
            startActivity(mainIntent());
            finishAndRemoveTask();
            return;
        }
        if (!runs) {
            loadNativeLibrary();
            removeStaleTasks();
            runs = true;
        }
        kept = WINDOWS.computeIfAbsent(window, opened -> new Kept());
        kept.by = this;
        alive++;
        super.onCreate(state);
        Window shown = getWindow();
        shown.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
                | WindowManager.LayoutParams.SOFT_INPUT_STATE_HIDDEN);
        if (Build.VERSION.SDK_INT >= 30) {
            shown.setDecorFitsSystemWindows(false);
        } else {
            shown.getDecorView().setSystemUiVisibility(EDGE_TO_EDGE);
        }
        BeuiView view = new BeuiView(this);
        setContentView(new BeuiView.Host(this, view));
        keepUnseen();
        view.requestFocus();
        BeuiView.nativeCreate(window, this, view, getAssets(), getFilesDir().getAbsolutePath());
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
     * The window `intent` shows, which the data of one to a `BeuiWindow` names: the system finds
     * the task that shows a document by it. Any app may open the main one with data of its own.
     */
    private static long windowOf(Intent intent) {
        ComponentName shows = intent == null ? null : intent.getComponent();
        boolean beside = shows != null && BeuiWindow.class.getName().equals(shows.getClassName());
        return beside ? Long.parseLong(intent.getData().getSchemeSpecificPart()) : MAIN_WINDOW;
    }

    private Intent mainIntent() {
        return getPackageManager().getLaunchIntentForPackage(getPackageName());
    }

    private Iterable<ActivityManager.AppTask> tasks() {
        return getSystemService(ActivityManager.class).getAppTasks();
    }

    /** The task that shows `window`, if there is one: a card among the recent apps, at least. */
    private ActivityManager.AppTask taskOf(long window) {
        for (ActivityManager.AppTask task : tasks()) {
            Intent intent = baseIntent(task);
            if (intent != null && windowOf(intent) == window) return task;
        }
        return null;
    }

    private static Intent baseIntent(ActivityManager.AppTask task) {
        try {
            return task.getTaskInfo().baseIntent;
        } catch (RuntimeException gone) {
            return null;
        }
    }

    /** The cards of windows that went with the process that had them. */
    private void removeStaleTasks() {
        for (ActivityManager.AppTask task : tasks()) {
            if (windowOf(baseIntent(task)) != MAIN_WINDOW) task.finishAndRemoveTask();
        }
    }

    /**
     * Brings `window` before the person, in the task it has or else in one of its own. Called by
     * beui on its own thread, as `closeWindow`.
     */
    public void showWindow(long window) {
        runOnUiThread(() -> {
            ActivityManager.AppTask task = taskOf(window);
            if (task != null) {
                task.moveToFront();
            } else if (window == MAIN_WINDOW) {
                startActivity(mainIntent());
            } else {
                WINDOWS.computeIfAbsent(window, opened -> new Kept());
                startActivity(new Intent(this, BeuiWindow.class)
                        .setData(Uri.fromParts(WINDOW_SCHEME, Long.toString(window), null))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_DOCUMENT));
            }
        });
    }

    /** Takes `window`, which the program closed, away from the person. */
    public void closeWindow(long window) {
        runOnUiThread(() -> {
            forget(window);
            ActivityManager.AppTask task = taskOf(window);
            if (task != null) task.finishAndRemoveTask();
        });
    }

    /**
     * Names its task as the window is called, with the glyph `coverage` draws, `side` by `side`, in
     * the colour `glyph` on a `plate`. With no glyph it has the app's icon.
     */
    @SuppressWarnings("deprecation")
    void describe(String title, int side, byte[] coverage, int plate, int glyph) {
        Bitmap icon = side == 0 ? null : icon(side, coverage, plate, glyph);
        setTaskDescription(new ActivityManager.TaskDescription(title.isEmpty() ? null : title, icon));
    }

    private static Bitmap icon(int side, byte[] coverage, int plate, int glyph) {
        Bitmap mask = Bitmap.createBitmap(side, side, Bitmap.Config.ALPHA_8);
        mask.copyPixelsFromBuffer(ByteBuffer.wrap(coverage));
        int across = side * 2;
        Bitmap icon = Bitmap.createBitmap(across, across, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(icon);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(plate);
        canvas.drawCircle(side, side, side, paint);
        paint.setColor(glyph);
        canvas.drawBitmap(mask, side / 2f, side / 2f, paint);
        return icon;
    }

    /** Ends what shows the window, as the program exited. */
    void end() {
        if (window == MAIN_WINDOW) {
            finish();
        } else {
            finishAndRemoveTask();
        }
    }

    /** Nothing answers a dialog of a window that closed. */
    private static void forget(long window) {
        Kept kept = WINDOWS.remove(window);
        if (kept == null) return;
        if (kept.picking != 0) BeuiView.nativeFilePicked(kept.picking, null, -1, null);
        if (kept.saving != 0) BeuiView.nativeFileSaved(kept.saving, false, null);
    }

    private static void closed(long window) {
        if (window == MAIN_WINDOW || !WINDOWS.containsKey(window)) return;
        forget(window);
        BeuiView.nativeClosed(window);
    }

    /**
     * Finds the windows whose cards were swiped away while no activity showed them, of which the
     * system tells nobody.
     */
    private void findClosed() {
        for (long window : WINDOWS.keySet()) {
            if (window != MAIN_WINDOW && taskOf(window) == null) closed(window);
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
        if (kept.revealed) return;
        View content = findViewById(android.R.id.content);
        content.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener() {
            @Override
            public boolean onPreDraw() {
                if (!kept.revealed) return false;
                content.getViewTreeObserver().removeOnPreDrawListener(this);
                return true;
            }
        });
    }

    /** One watch for all the activities there are. */
    private void watchNetwork() {
        if (Build.VERSION.SDK_INT < 24 || networkCallback != null) return;
        ConnectivityManager connectivity = connectivity();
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

    private ConnectivityManager connectivity() {
        return getApplicationContext().getSystemService(ConnectivityManager.class);
    }

    @Override
    protected void onPause() {
        // What is under way is over, as it is for beui, whether Android says so or not.
        endBack();
        super.onPause();
    }

    @Override
    protected void onStop() {
        if (!stale && --showing == 0) BeuiView.nativeLifecycle(LIFECYCLE_BACKGROUND);
        super.onStop();
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (stale) return;
        if (showing++ == 0) BeuiView.nativeLifecycle(LIFECYCLE_FOREGROUND);
        findClosed();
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
                BeuiView.nativeBack(window, BACK_INVOKED, 1f, 0);
            }
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (!stale) BeuiView.nativeFocus(window, this, focused);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (stale) return;
        if (--alive == 0 && networkCallback != null) {
            ConnectivityManager connectivity = connectivity();
            if (connectivity != null) connectivity.unregisterNetworkCallback(networkCallback);
            networkCallback = null;
        }
        // One the system ends to save memory is not finishing: its window stays, and has another
        // activity once it is shown again. And one that finishes ends only once what is over it
        // shows, which may be another activity of the same window: left with Back and shown again
        // at once, or closed by the program and opened anew.
        if (isFinishing() && kept.by == this && !reopened(window, kept)) closed(window);
    }

    /** Whether the program closed the window `kept` is of, and has opened it again since. */
    static boolean reopened(long window, Kept kept) {
        Kept now = WINDOWS.get(window);
        return now != null && now != kept;
    }

    /** Hears that the person answered, by the activity that shows the window they were asked in. */
    public interface Answered {
        void answered(BeuiActivity by);
    }

    /**
     * Asks the person for `permission` in this window, and tells `then` once they answered, or once
     * another is asked for.
     */
    public void askPermission(String permission, Answered then) {
        if (answered != null) answered.answered(this);
        answered = then;
        requestPermissions(new String[] {permission}, PERMISSION_REQUEST);
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        if (request != PERMISSION_REQUEST || answered == null) return;
        Answered then = answered;
        answered = null;
        then.answered(this);
    }

    void pickFile(long id, String mimeTypes) {
        if (kept.picking != 0) BeuiView.nativeFilePicked(kept.picking, null, -1, null);
        kept.picking = id;
        String[] types = mimeTypes.isEmpty() ? new String[0] : mimeTypes.split(",");
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(types.length == 1 ? types[0] : "*/*");
        if (types.length > 1) intent.putExtra(Intent.EXTRA_MIME_TYPES, types);
        try {
            startActivityForResult(intent, PICK_FILE_REQUEST);
        } catch (Exception error) {
            kept.picking = 0;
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
        if (kept.saving != 0) BeuiView.nativeFileSaved(kept.saving, false, null);
        kept.saving = id;
        kept.savingData = data;
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(mimeType.isEmpty() ? "application/octet-stream" : mimeType);
        intent.putExtra(Intent.EXTRA_TITLE, name);
        try {
            startActivityForResult(intent, SAVE_FILE_REQUEST);
        } catch (Exception error) {
            kept.saving = 0;
            kept.savingData = null;
            BeuiView.nativeFileSaved(id, false, "No app is available to save a file");
        }
    }

    private void finishSaving(int result, Intent data) {
        long id = kept.saving;
        byte[] bytes = kept.savingData;
        kept.saving = 0;
        kept.savingData = null;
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
        long id = kept.picking;
        kept.picking = 0;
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
                    : () -> BeuiView.nativeBack(activity.window, BACK_INVOKED, 1f, 0);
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
            BeuiView.nativeBack(activity.window, BACK_STARTED, event.getProgress(), event.getSwipeEdge());
        }

        @Override
        public void onBackProgressed(BackEvent event) {
            BeuiView.nativeBack(activity.window, BACK_PROGRESSED, event.getProgress(), event.getSwipeEdge());
        }

        @Override
        public void onBackCancelled() {
            BeuiView.nativeBack(activity.window, BACK_CANCELLED, 0f, 0);
            activity.endBack();
        }

        @Override
        public void onBackInvoked() {
            BeuiView.nativeBack(activity.window, BACK_INVOKED, 1f, 0);
            activity.endBack();
        }
    }
}
