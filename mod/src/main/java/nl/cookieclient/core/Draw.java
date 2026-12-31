package nl.cookieclient.core;

/** Shapes built from rectangles. */
public final class Draw {
    private Draw() {}

    private static int inset(int row, int radius) {
        double dy = radius - row - 0.5;
        return (int) Math.round(radius - Math.sqrt(radius * radius - dy * dy));
    }

    public static void round(Canvas c, int x, int y, int w, int h, int radius, int argb) {
        int r = Math.max(0, Math.min(radius, Math.min(w, h) / 2));
        for (int row = 0; row < r; row++) {
            int i = inset(row, r);
            c.rect(x + i, y + row, w - 2 * i, 1, argb);
            c.rect(x + i, y + h - 1 - row, w - 2 * i, 1, argb);
        }
        c.rect(x, y + r, w, h - 2 * r, argb);
    }

    /** Rounded card with a one unit border. */
    public static void card(Canvas c, int x, int y, int w, int h, int radius, int fill, int border) {
        round(c, x, y, w, h, radius, border);
        round(c, x + 1, y + 1, w - 2, h - 2, radius - 1, fill);
    }

    public static void vertical(Canvas c, int x, int y, int w, int h, int top, int bottom) {
        int step = Math.max(2, h / 90);
        for (int row = 0; row < h; row += step) {
            float t = h <= 1 ? 0 : (float) row / (h - 1);
            c.rect(x, y + row, w, Math.min(step, h - row), Theme.mix(top, bottom, t));
        }
    }

    public static void centered(Canvas c, String text, int centerX, int y, int argb, int scale) {
        c.text(text, centerX - c.textWidth(text, scale) / 2, y, argb, scale);
    }

    /** Cuts text so it fits, ending in "..". */
    public static String fit(Canvas c, String text, int width, int scale) {
        if (c.textWidth(text, scale) <= width) return text;
        String cut = text;
        while (!cut.isEmpty() && c.textWidth(cut + "..", scale) > width) {
            cut = cut.substring(0, cut.length() - 1);
        }
        return cut + "..";
    }

    /** Splits text on spaces into at most {@code max} lines. */
    public static java.util.List<String> wrap(Canvas c, String text, int width, int max) {
        var lines = new java.util.ArrayList<String>();
        String line = "";
        for (String word : text.split(" ")) {
            String next = line.isEmpty() ? word : line + " " + word;
            if (c.textWidth(next, 1) <= width || line.isEmpty()) {
                line = next;
            } else {
                lines.add(line);
                line = word;
            }
        }
        if (!line.isEmpty()) lines.add(line);
        if (lines.size() > max) {
            String last = String.join(" ", lines.subList(max - 1, lines.size()));
            var cut = new java.util.ArrayList<>(lines.subList(0, max - 1));
            cut.add(fit(c, last, width, 1));
            return cut;
        }
        return lines;
    }

    /** 8x8 pixel icon: '#' is filled. */
    public static void icon(Canvas c, String bits, int x, int y, int pixel, int argb) {
        for (int i = 0; i < 64 && i < bits.length(); i++) {
            if (bits.charAt(i) == '#') c.rect(x + (i % 8) * pixel, y + (i / 8) * pixel, pixel, pixel, argb);
        }
    }
}
