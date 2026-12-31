package nl.cookieclient.core;

import java.awt.image.BufferedImage;

/** Everything the UI draws. Minecraft and the test harness each implement it. */
public interface Canvas {
    /** Height of one line of text at scale 1. */
    int LINE = 9;

    int width();

    int height();

    void rect(int x, int y, int w, int h, int argb);

    void text(String text, int x, int y, int argb, int scale);

    int textWidth(String text, int scale);

    /** Draws a picture stretched to the box. {@code id} is the cache key. */
    void image(String id, BufferedImage picture, int x, int y, int w, int h);

    void pushClip(int x, int y, int w, int h);

    void popClip();

    /** A real item icon (16x16). Only Minecraft can draw these. */
    default void item(Object stack, int x, int y) {
        rect(x + 3, y + 3, 10, 10, 0xFF8C8C96);
    }
}
