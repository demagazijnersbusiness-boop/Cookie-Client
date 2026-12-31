package nl.cookieclient.core;

import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.image.BufferedImage;
import java.util.ArrayDeque;

/** Renders the menus to an image outside Minecraft, with a stand-in font. */
final class AwtCanvas implements Canvas {
    final BufferedImage out;
    private final Graphics2D g;
    private final int scale;
    private final ArrayDeque<Shape> clips = new ArrayDeque<>();

    AwtCanvas(int width, int height, int scale) {
        this.scale = scale;
        out = new BufferedImage(width * scale, height * scale, BufferedImage.TYPE_INT_ARGB);
        g = out.createGraphics();
        g.scale(scale, scale);
        g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
    }

    public int width() {
        return out.getWidth() / scale;
    }

    public int height() {
        return out.getHeight() / scale;
    }

    public void rect(int x, int y, int w, int h, int argb) {
        if (w <= 0 || h <= 0) return;
        g.setColor(new Color(argb, true));
        g.fillRect(x, y, w, h);
    }

    private Font font(int size) {
        return new Font(Font.SANS_SERIF, Font.PLAIN, 9 * size);
    }

    public void text(String text, int x, int y, int argb, int size) {
        g.setFont(font(size));
        g.setColor(new Color(argb, true));
        g.drawString(text, x, y + 8 * size);
    }

    public int textWidth(String text, int size) {
        return g.getFontMetrics(font(size)).stringWidth(text);
    }

    public void image(String id, BufferedImage picture, int x, int y, int w, int h) {
        g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
        g.drawImage(picture.getScaledInstance(w * scale, h * scale, java.awt.Image.SCALE_SMOOTH), x, y, w, h, null);
    }

    public void pushClip(int x, int y, int w, int h) {
        clips.push(g.getClip() == null ? new java.awt.Rectangle(0, 0, width(), height()) : g.getClip());
        g.clipRect(x, y, w, h);
    }

    public void popClip() {
        g.setClip(clips.pop());
    }
}
