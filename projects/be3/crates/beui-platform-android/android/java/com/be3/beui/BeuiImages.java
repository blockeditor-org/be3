package com.be3.beui;

import android.content.ContentResolver;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;

/** Images other apps give by a URI, on the clipboard or from the keyboard. */
final class BeuiImages {
    /** What a phone has the memory to decode, at 4 bytes each. */
    private static final long MOST_PIXELS = 50_000_000;

    private BeuiImages() {}

    /**
     * Reads the image at `uri` on a thread of its own and hands it to beui as a PNG, as `id`; then
     * runs `read`, until which the right to read it must hold.
     */
    static void read(Context context, long id, Uri uri, Runnable read) {
        new Thread(() -> {
            int file = -1;
            boolean tooLarge = false;
            try {
                file = png(context, uri).detachFd();
            } catch (TooLarge | OutOfMemoryError error) {
                tooLarge = true;
            } catch (Exception ignored) {
                // Told as one that can't be read.
            }
            BeuiView.nativeImageRead(id, file, tooLarge);
            read.run();
        }, "beui-image-paste").start();
    }

    /** The image as it is, a PNG, or a PNG of it, upright; of one that moves, its first picture. */
    private static ParcelFileDescriptor png(Context context, Uri uri) throws IOException {
        ContentResolver resolver = context.getContentResolver();
        if ("image/png".equals(resolver.getType(uri))) {
            ParcelFileDescriptor file = resolver.openFileDescriptor(uri, "r");
            if (file == null) throw new IOException("it could not be opened");
            return file;
        }
        Bitmap image = ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, uri),
                (decoder, info, source) -> {
                    long pixels = (long) info.getSize().getWidth() * info.getSize().getHeight();
                    if (pixels > MOST_PIXELS) throw new TooLarge();
                    decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                });
        File file = File.createTempFile("pasted", null, context.getCacheDir());
        try (OutputStream to = new FileOutputStream(file)) {
            if (!image.compress(Bitmap.CompressFormat.PNG, 100, to)) {
                throw new IOException("it could not be written");
            }
            return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY);
        } finally {
            image.recycle();
            file.delete();
        }
    }

    private static final class TooLarge extends RuntimeException {}
}
