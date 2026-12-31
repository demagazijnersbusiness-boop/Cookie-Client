package nl.cookieclient.core;

import java.awt.image.BufferedImage;

/** Resizes pictures without AWT's asynchronous image loading. */
public final class Pictures {
    private Pictures() {}

    /** Averages all source pixels under each target pixel; enlarging repeats pixels. */
    public static BufferedImage resize(BufferedImage source, int width, int height) {
        int sw = source.getWidth();
        int sh = source.getHeight();
        int[] in = source.getRGB(0, 0, sw, sh, null, 0, sw);
        int[] out = new int[width * height];
        for (int y = 0; y < height; y++) {
            int y0 = (int) ((long) y * sh / height);
            int y1 = Math.max(y0 + 1, (int) ((long) (y + 1) * sh / height));
            for (int x = 0; x < width; x++) {
                int x0 = (int) ((long) x * sw / width);
                int x1 = Math.max(x0 + 1, (int) ((long) (x + 1) * sw / width));
                long a = 0;
                long r = 0;
                long g = 0;
                long b = 0;
                for (int sy = y0; sy < y1; sy++) {
                    for (int sx = x0; sx < x1; sx++) {
                        int p = in[sy * sw + sx];
                        int alpha = p >>> 24;
                        a += alpha;
                        // Weighted by alpha, so transparent pixels add no dark edge.
                        r += (long) ((p >> 16) & 255) * alpha;
                        g += (long) ((p >> 8) & 255) * alpha;
                        b += (long) (p & 255) * alpha;
                    }
                }
                if (a > 0) {
                    int count = (x1 - x0) * (y1 - y0);
                    out[y * width + x] = (int) (a / count) << 24 | (int) (r / a) << 16
                            | (int) (g / a) << 8 | (int) (b / a);
                }
            }
        }
        BufferedImage result = new BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB);
        result.setRGB(0, 0, width, height, out, 0, width);
        return result;
    }
}
