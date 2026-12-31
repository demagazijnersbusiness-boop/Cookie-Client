package nl.cookieclient.core;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import javax.imageio.ImageIO;

/** Main menu backgrounds: a few drawn themes plus the player's own images. */
public final class Backgrounds {
    public static final String[] THEMES = {"Minecraft panorama", "Night sky", "Purple glow", "Deep amethyst",
        "Own picture"};
    public static final int CUSTOM = 4;

    private final Path dir;
    private String loadedName = "";
    private BufferedImage loaded;

    public Backgrounds(Path dir) {
        this.dir = dir;
    }

    public Path dir() {
        return dir;
    }

    public List<String> images() {
        try (var files = Files.list(dir)) {
            return files.map(f -> f.getFileName().toString())
                    .filter(f -> f.toLowerCase(java.util.Locale.ROOT).matches(".*\\.(png|jpe?g)"))
                    .sorted()
                    .toList();
        } catch (IOException e) {
            return List.of();
        }
    }

    private BufferedImage custom(String name) {
        if (name.equals(loadedName)) return loaded;
        loadedName = name;
        loaded = null;
        Path file = dir.resolve(name).normalize();
        try {
            if (file.startsWith(dir) && Files.isRegularFile(file) && Files.size(file) < 12 * 1024 * 1024) {
                loaded = ImageIO.read(file.toFile());
            }
        } catch (IOException | RuntimeException e) {
            loaded = null;
        }
        return loaded;
    }

    public void draw(Canvas c, int theme, String customName, BufferedImage art, long time, boolean animate) {
        int w = c.width();
        int h = c.height();
        double t = animate ? time / 1000.0 : 0;
        BufferedImage picture = theme == CUSTOM ? custom(customName) : theme == 0 ? art : null;
        if (picture != null) {
            cover(c, (theme == CUSTOM ? "custom/" + customName : "art"), picture, w, h);
        } else if (theme == 2) {
            Draw.vertical(c, 0, 0, w, h, 0xFF1C0C38, 0xFF8A4AC8);
            hills(c, h - 90, 30, 0xFF3A1C66, 3);
            hills(c, h - 50, 22, 0xFF1C0E34, 8);
        } else {
            Draw.vertical(c, 0, 0, w, h, theme == 3 ? 0xFF1A0E2C : 0xFF0C0818, theme == 3 ? 0xFF090512 : 0xFF241440);
            for (int i = 0; i < 70; i++) {
                // Stars at night, slowly falling crumbs for chocolate.
                int x = Math.floorMod(i * 7919, Math.max(1, w));
                int y = Math.floorMod(i * 3571 + (theme == 3 ? (int) (t * (6 + i % 7)) : 0), Math.max(1, h));
                float glow = 0.35f + 0.35f * (float) Math.sin(t * 1.5 + i);
                c.rect(x, y, 1 + i % 2, 1 + i % 2, Theme.alpha(theme == 3 ? 0xFFB080F0 : 0xFFF0E8FF, glow));
            }
            if (theme != 3) {
                hills(c, h - 60, 26, 0xFF150C28, 5);
                hills(c, h - 30, 14, 0xFF0B0618, 11);
            }
        }
    }

    /** Blocky hills, in Minecraft style. */
    private static void hills(Canvas c, int base, int amplitude, int color, int seed) {
        for (int x = 0; x < c.width(); x += 12) {
            int i = x / 12 + seed * 17;
            double n = Math.sin(i * 0.19) * 0.6 + Math.sin(i * 0.53 + seed) * 0.4;
            int top = base - (int) (Math.round(n * amplitude / 6.0) * 6);
            c.rect(x, top, 12, c.height() - top, color);
        }
    }

    /** Fills the screen and keeps the picture's proportions. */
    private static void cover(Canvas c, String id, BufferedImage picture, int w, int h) {
        double scale = Math.max((double) w / picture.getWidth(), (double) h / picture.getHeight());
        int dw = (int) Math.ceil(picture.getWidth() * scale);
        int dh = (int) Math.ceil(picture.getHeight() * scale);
        c.pushClip(0, 0, w, h);
        c.image(id, picture, (w - dw) / 2, (h - dh) / 2, dw, dh);
        c.popClip();
    }
}
