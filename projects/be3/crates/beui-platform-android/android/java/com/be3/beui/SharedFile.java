package com.be3.beui;

import android.app.Activity;
import android.content.ClipData;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.util.Log;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.URLConnection;

/**
 * The file last handed to the system's share sheet, which the app the person chose reads. Nobody
 * else can: the provider is not exported, and the intent grants that app the one file. A program
 * that shares files has it in its manifest, by its package's name and ".shared".
 */
public final class SharedFile extends ContentProvider {
    /** Shares {@code data} as a file named {@code name}, in place of the one shared before. */
    static void share(Activity activity, String name, byte[] data) {
        new Thread(() -> {
            forget(activity);
            File file = new File(directory(activity), name);
            file.getParentFile().mkdirs();
            try (OutputStream to = new FileOutputStream(file)) {
                to.write(data);
            } catch (IOException error) {
                Log.e("beui", "could not write the file to share", error);
                return;
            }
            Uri uri = new Uri.Builder()
                    .scheme("content")
                    .authority(activity.getPackageName() + ".shared")
                    .appendPath(name)
                    .build();
            Intent send = new Intent(Intent.ACTION_SEND);
            send.setType(type(name));
            send.putExtra(Intent.EXTRA_STREAM, uri);
            // The chooser hands on the grant of what the clip names.
            send.setClipData(ClipData.newRawUri(name, uri));
            send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            activity.runOnUiThread(() -> activity.startActivity(Intent.createChooser(send, null)));
        }, "beui-file-sharer").start();
    }

    /** Deletes it: an app that has it open reads it to its end. */
    static void forget(Context context) {
        File[] files = directory(context).listFiles();
        if (files == null) return;
        for (File file : files) file.delete();
    }

    private static File directory(Context context) {
        return new File(context.getCacheDir(), "shared");
    }

    private static String type(String name) {
        String type = URLConnection.guessContentTypeFromName(name);
        return type == null ? "application/octet-stream" : type;
    }

    private File file(Uri uri) {
        String name = uri.getLastPathSegment();
        // Its name alone, whatever the address says.
        return new File(directory(getContext()), new File(name == null ? "" : name).getName());
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public String getType(Uri uri) {
        return type(file(uri).getName());
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public Cursor query(Uri uri, String[] columns, String selection, String[] arguments,
            String order) {
        File file = file(uri);
        MatrixCursor cursor = new MatrixCursor(
                new String[] { OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE });
        cursor.addRow(new Object[] { file.getName(), file.length() });
        return cursor;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] arguments) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int delete(Uri uri, String selection, String[] arguments) {
        throw new UnsupportedOperationException();
    }
}
