package com.be3.beui;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.widget.Toast;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

/** Images other apps give by a URI, on the clipboard or from the keyboard. */
final class BeuiImages {
    private static final int MOST_BYTES = 64 << 20;
    /** What one that is no PNG is shrunk to: a phone has the memory for it, at 4 bytes a pixel. */
    private static final double MOST_PIXELS = 16_000_000;
    /** How long an app that serves one may take. */
    private static final long WAIT_NANOS = TimeUnit.SECONDS.toNanos(20);
    private static final byte[] PNG = { (byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n' };
    /** One at a time, so that two pastes keep their order. */
    private static final ExecutorService READS = Executors.newSingleThreadExecutor();

    private BeuiImages() {}

    /**
     * Reads the image at `uri` and hands `done` a PNG of it, or null once the person is told why
     * there is none. It runs on another thread, and `uri` must stay readable until then.
     */
    static void read(Context context, Uri uri, Consumer<byte[]> done) {
        Context app = context.getApplicationContext();
        long until = System.nanoTime() + WAIT_NANOS;
        READS.execute(() -> {
            // On a thread of its own, which is left to itself once it takes too long.
            FutureTask<byte[]> reading = new FutureTask<>(() -> png(app, uri));
            Thread reader = new Thread(reading, "beui-image-paste");
            reader.setDaemon(true);
            reader.start();
            byte[] png = null;
            try {
                png = reading.get(until - System.nanoTime(), TimeUnit.NANOSECONDS);
            } catch (Exception failed) {
                reading.cancel(true);
                boolean large = failed instanceof ExecutionException
                        && failed.getCause() instanceof TooLarge;
                say(app, large ? "This image is too large to paste"
                        : "This image couldn't be read");
            }
            done.accept(png);
        });
    }

    /** Tells the person `text` in the system's own passing notice, from any thread. */
    static void say(Context context, String text) {
        Context app = context.getApplicationContext();
        new Handler(Looper.getMainLooper())
                .post(() -> Toast.makeText(app, text, Toast.LENGTH_LONG).show());
    }

    /** The image as it is, a PNG, or a PNG of it, upright; of one that moves, its first picture. */
    private static byte[] png(Context context, Uri uri) throws IOException {
        byte[] image = bytes(context, uri);
        if (Arrays.equals(Arrays.copyOf(image, PNG.length), PNG)) return image;
        Bitmap shown = ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(image)),
                (decoder, info, source) -> {
                    int width = info.getSize().getWidth();
                    int height = info.getSize().getHeight();
                    double scale = Math.sqrt(MOST_PIXELS / ((double) width * height));
                    if (scale < 1) {
                        decoder.setTargetSize(Math.max(1, (int) (width * scale)),
                                Math.max(1, (int) (height * scale)));
                    }
                    decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                });
        ByteArrayOutputStream png = new ByteArrayOutputStream();
        if (!shown.compress(Bitmap.CompressFormat.PNG, 100, png)) {
            throw new IOException("it could not be written");
        }
        if (png.size() > MOST_BYTES) throw new TooLarge();
        return png.toByteArray();
    }

    private static byte[] bytes(Context context, Uri uri) throws IOException {
        ByteArrayOutputStream image = new ByteArrayOutputStream();
        try (InputStream from = context.getContentResolver().openInputStream(uri)) {
            if (from == null) throw new IOException("it could not be opened");
            byte[] some = new byte[1 << 16];
            for (int count; (count = from.read(some)) >= 0; ) {
                image.write(some, 0, count);
                if (image.size() > MOST_BYTES) throw new TooLarge();
            }
        }
        return image.toByteArray();
    }

    private static final class TooLarge extends IOException {}
}
