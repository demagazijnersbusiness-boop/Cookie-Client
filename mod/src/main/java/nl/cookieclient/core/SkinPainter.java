package nl.cookieclient.core;

import java.awt.image.BufferedImage;

/** Draws a skin pixel by pixel, so it is always sharp. */
public final class SkinPainter {
    private SkinPainter() {}

    /** Copies a w×h block of the texture to (x, y) with {@code size} units per pixel. */
    private static void part(Canvas c, BufferedImage skin, int u, int v, int w, int h,
            int x, int y, int size, boolean mirror) {
        if (u + w > skin.getWidth() || v + h > skin.getHeight()) return;
        for (int row = 0; row < h; row++) {
            for (int col = 0; col < w; col++) {
                int argb = skin.getRGB(u + (mirror ? w - 1 - col : col), v + row);
                if ((argb >>> 24) > 8) c.rect(x + col * size, y + row * size, size, size, argb);
            }
        }
    }

    public static void head(Canvas c, BufferedImage skin, int x, int y, int size) {
        part(c, skin, 8, 8, 8, 8, x, y, size, false);
        part(c, skin, 40, 8, 8, 8, x, y, size, false);
    }

    /** Full figure, 16×32 skin pixels. */
    public static void body(Canvas c, BufferedImage skin, boolean slim, boolean back,
            int x, int y, int size) {
        boolean modern = skin.getHeight() >= 64;
        int arm = slim && modern ? 3 : 4;
        int armX = x + (4 - arm) * size;
        // The player's right side is on the viewer's left from the front.
        int leftOfViewer = back ? 1 : 0;

        part(c, skin, back ? 24 : 8, 8, 8, 8, x + 4 * size, y, size, false);
        part(c, skin, back ? 32 : 20, 20, 8, 12, x + 4 * size, y + 8 * size, size, false);

        int rightArmU = back ? 44 + arm + 4 : 44;
        int leftArmU = back ? 36 + arm + 4 : 36;
        int viewerLeftX = armX;
        int viewerRightX = x + 12 * size;
        if (modern) {
            int lu = leftOfViewer == 0 ? rightArmU : leftArmU;
            int lv = leftOfViewer == 0 ? 20 : 52;
            int ru = leftOfViewer == 0 ? leftArmU : rightArmU;
            int rv = leftOfViewer == 0 ? 52 : 20;
            part(c, skin, lu, lv, arm, 12, viewerLeftX, y + 8 * size, size, false);
            part(c, skin, ru, rv, arm, 12, viewerRightX, y + 8 * size, size, false);
        } else {
            int u = back ? 52 : 44;
            part(c, skin, u, 20, 4, 12, viewerLeftX, y + 8 * size, size, back);
            part(c, skin, u, 20, 4, 12, viewerRightX, y + 8 * size, size, !back);
        }

        int legU = back ? 12 : 4;
        if (modern) {
            int leftLegU = back ? 28 : 20;
            part(c, skin, back ? leftLegU : legU, back ? 52 : 20, 4, 12, x + 4 * size, y + 20 * size, size, false);
            part(c, skin, back ? legU : leftLegU, back ? 20 : 52, 4, 12, x + 8 * size, y + 20 * size, size, false);
        } else {
            part(c, skin, legU, 20, 4, 12, x + 4 * size, y + 20 * size, size, back);
            part(c, skin, legU, 20, 4, 12, x + 8 * size, y + 20 * size, size, !back);
        }

        // Outer layers. Old 64×32 skins only have the hat.
        part(c, skin, back ? 56 : 40, 8, 8, 8, x + 4 * size, y, size, false);
        if (!modern) return;
        part(c, skin, back ? 32 : 20, 36, 8, 12, x + 4 * size, y + 8 * size, size, false);
        int rightSleeveU = back ? 44 + arm + 4 : 44;
        int leftSleeveU = back ? 52 + arm + 4 : 52;
        part(c, skin, back ? leftSleeveU : rightSleeveU, back ? 52 : 36, arm, 12, viewerLeftX, y + 8 * size, size, false);
        part(c, skin, back ? rightSleeveU : leftSleeveU, back ? 36 : 52, arm, 12, viewerRightX, y + 8 * size, size, false);
        part(c, skin, legU, back ? 52 : 36, 4, 12, x + 4 * size, y + 20 * size, size, false);
        part(c, skin, legU, back ? 36 : 52, 4, 12, x + 8 * size, y + 20 * size, size, false);
    }

    /** The visible side of a cape, 10×16 pixels. */
    public static void cape(Canvas c, BufferedImage cape, int x, int y, int size) {
        if (cape.getWidth() == 64) part(c, cape, 1, 1, 10, 16, x, y, size, false);
    }
}
