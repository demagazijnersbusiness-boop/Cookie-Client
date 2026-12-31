package nl.cookieclient.core;

import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** Draws the HUD modules. */
public final class Hud {
    public record Box(int x, int y, int w, int h) {
        boolean contains(double px, double py) {
            return px >= x && py >= y && px < x + w && py < y + h;
        }
    }

    private Hud() {}

    private static final String[] DIRECTIONS = {"South", "South-West", "West", "North-West", "North", "North-East",
        "East", "South-East"};

    public static void draw(Canvas c, Store store, GameData data) {
        draw(c, store, data, true);
    }

    /** {@code plus} is false without Crystal+, which hides the extra mods. */
    public static void draw(Canvas c, Store store, GameData data, boolean plus) {
        sample(data);
        for (Module module : Modules.ALL) {
            if (!store.enabled(module.id()) || (!plus && Modules.plusOnly(module.id()))) continue;
            if (module.hud()) draw(c, store, module, data);
            else if (module.id().equals("crosshair")) crosshair(c, store);
        }
    }

    private static final int[] history = new int[60];
    private static long lastSample;
    private static double lastX;
    private static double lastZ;
    private static double speed;

    /** Ten samples a second for the graph and the speedometer. */
    private static void sample(GameData d) {
        long now = System.nanoTime();
        double seconds = (now - lastSample) / 1e9;
        if (seconds < 0.1) return;
        double moved = Math.hypot(d.x() - lastX, d.z() - lastZ);
        // A long pause or a teleport is not speed.
        speed = seconds < 0.5 && moved < 40 ? moved / seconds : 0;
        lastSample = now;
        lastX = d.x();
        lastZ = d.z();
        System.arraycopy(history, 1, history, 0, history.length - 1);
        history[history.length - 1] = d.fps();
    }

    private static int colour(Store store, String id) {
        return switch ((int) store.option(id, "color")) {
            case 1 -> Theme.accent(store.settings().accent);
            case 2 -> Theme.SUCCESS;
            case 3 -> 0xFF7AB8F5;
            default -> 0xFFFFFFFF;
        };
    }

    private static void crosshair(Canvas c, Store store) {
        int x = c.width() / 2;
        int y = c.height() / 2;
        int size = (int) store.option("crosshair", "size");
        int gap = (int) store.option("crosshair", "gap");
        int color = colour(store, "crosshair");
        switch ((int) store.option("crosshair", "style")) {
            case 1 -> Draw.round(c, x - size / 2, y - size / 2, size, size, size / 2, color);
            case 2 -> {
                c.rect(x - size, y - size, size * 2 + 1, 1, color);
                c.rect(x - size, y + size, size * 2 + 1, 1, color);
                c.rect(x - size, y - size, 1, size * 2 + 1, color);
                c.rect(x + size, y - size, 1, size * 2 + 1, color);
            }
            default -> {
                c.rect(x - gap - size, y, size, 1, color);
                c.rect(x + gap + 1, y, size, 1, color);
                c.rect(x, y - gap - size, 1, size, color);
                c.rect(x, y + gap + 1, 1, size, color);
            }
        }
    }

    private static Box fpsGraph(Canvas c, Store store, Module module, int s, boolean background, int color) {
        int w = 64 * s;
        int h = 32 * s;
        Box box = place(c, store, module, w, h);
        if (background) Draw.round(c, box.x, box.y, w, h, 3, 0x99101014);
        int top = 60;
        for (int fps : history) top = Math.max(top, fps);
        for (int i = 0; i < history.length; i++) {
            int bar = history[i] * (h - 4 * s) / top;
            c.rect(box.x + 2 * s + i * s, box.y + h - 2 * s - bar, s, bar, color);
        }
        return box;
    }

    private static Box compass(Canvas c, Store store, Module module, GameData d, int s,
            boolean background, int color) {
        int w = 120 * s;
        int h = 16 * s;
        Box box = place(c, store, module, w, h);
        if (background) Draw.round(c, box.x, box.y, w, h, 3, 0x99101014);
        String[] marks = {"S", "SW", "W", "NW", "N", "NE", "E", "SE"};
        for (int i = 0; i < 8; i++) {
            // -180..180 degrees from where the player looks.
            float delta = ((i * 45 - d.yaw()) % 360 + 540) % 360 - 180;
            int x = box.x + w / 2 + Math.round(delta * s * 0.8f) - c.textWidth(marks[i], s) / 2;
            if (x >= box.x + 2 && x + c.textWidth(marks[i], s) <= box.x + w - 2) {
                c.text(marks[i], x, box.y + 4 * s, color, s);
            }
        }
        c.rect(box.x + w / 2, box.y, s, 3 * s, Theme.accent(store.settings().accent));
        return box;
    }

    private static String waypoint(Store store, GameData d) {
        Store.Settings w = store.settings();
        if (!w.waypoint) return "No waypoint set";
        double dx = w.waypointX - d.x();
        double dz = w.waypointZ - d.z();
        float bearing = (float) Math.toDegrees(Math.atan2(-dx, dz));
        float turn = ((bearing - d.yaw()) % 360 + 540) % 360 - 180;
        String way = Math.abs(turn) < 20 ? "ahead" : Math.abs(turn) > 160 ? "behind" : turn < 0 ? "left" : "right";
        return "Waypoint " + Math.round(Math.hypot(dx, dz)) + " m " + way;
    }

    /** Draws one module and returns where it ended up. */
    public static Box draw(Canvas c, Store store, Module module, GameData data) {
        int size = (int) store.option(module.id(), "scale");
        boolean background = store.option(module.id(), "background") > 0;
        int accent = Theme.accent(store.settings().accent);
        int color = switch ((int) store.option(module.id(), "color")) {
            case 1 -> accent;
            case 2 -> Theme.SUCCESS;
            case 3 -> 0xFF7AB8F5;
            default -> 0xFFFFFFFF;
        };
        return switch (module.id()) {
            case "fpsgraph" -> fpsGraph(c, store, module, size, background, color);
            case "compass" -> compass(c, store, module, data, size, background, color);
            case "keystrokes" -> keystrokes(c, store, module, data, size, background, color, accent);
            case "armor" -> armor(c, store, module, data, size, background, color);
            default -> lines(c, store, module, lines(store, module, data), size, background, color);
        };
    }

    private static Box place(Canvas c, Store store, Module module, int w, int h) {
        Store.ModState state = store.state(module);
        return new Box(Math.round(state.x * Math.max(0, c.width() - w)),
                Math.round(state.y * Math.max(0, c.height() - h)), w, h);
    }

    private static String time(long seconds) {
        return seconds >= 3600
                ? String.format(Locale.ROOT, "%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60)
                : String.format(Locale.ROOT, "%d:%02d", seconds / 60, seconds % 60);
    }

    static List<String> lines(Store store, Module module, GameData d) {
        var out = new ArrayList<String>();
        switch (module.id()) {
            case "fps" -> out.add(d.fps() + " FPS");
            case "cps" -> out.add(d.leftCps() + " | " + d.rightCps() + " CPS");
            case "coordinates" -> {
                out.add(String.format(Locale.ROOT, "XYZ %.0f %.0f %.0f",
                        Math.floor(d.x()), Math.floor(d.y()), Math.floor(d.z())));
                if (store.option("coordinates", "chunk") > 0) {
                    out.add("Chunk " + Math.floorDiv((int) Math.floor(d.x()), 16) + " "
                            + Math.floorDiv((int) Math.floor(d.z()), 16));
                }
            }
            case "direction" -> out.add(DIRECTIONS[Math.floorMod(Math.round(d.yaw() / 45f), 8)]);
            case "ping" -> out.add(d.ping() < 0 ? "Ping -" : d.ping() + " ms");
            case "clock" -> out.add(LocalTime.now().format(DateTimeFormatter.ofPattern(
                    store.option("clock", "format") > 0 ? "h:mm a" : "HH:mm", Locale.ROOT)));
            case "session" -> out.add("Playtime " + time(d.sessionSeconds()));
            case "effects" -> d.effects().forEach(e -> out.add(e.name() + " "
                    + (e.seconds() < 0 ? "∞" : time(e.seconds()))));
            case "memory" -> out.add("RAM " + d.memoryUsed() + " / " + d.memoryMax() + " MB");
            case "speed" -> out.add(String.format(Locale.ROOT, "%.1f blocks/s", speed));
            case "waypoint" -> out.add(waypoint(store, d));
            default -> { }
        }
        return out;
    }

    private static Box lines(Canvas c, Store store, Module module, List<String> lines, int size,
            boolean background, int color) {
        if (lines.isEmpty()) return new Box(0, 0, 0, 0);
        int w = 0;
        for (String line : lines) w = Math.max(w, c.textWidth(line, size));
        w += 8 * size;
        int h = lines.size() * 10 * size + 4 * size;
        Box box = place(c, store, module, w, h);
        if (background) Draw.round(c, box.x, box.y, w, h, 3, 0x99101014);
        int y = box.y + 3 * size;
        for (String line : lines) {
            c.text(line, box.x + 4 * size, y, color, size);
            y += 10 * size;
        }
        return box;
    }

    private static Box keystrokes(Canvas c, Store store, Module module, GameData d, int s,
            boolean background, int color, int accent) {
        boolean mouse = store.option(module.id(), "mouse") > 0;
        boolean space = store.option(module.id(), "space") > 0;
        int key = 20 * s;
        int gap = 2 * s;
        int w = key * 3 + gap * 2;
        int h = key * 2 + gap + (mouse ? key + gap : 0) + (space ? 12 * s + gap : 0);
        Box box = place(c, store, module, w, h);
        int x = box.x;
        int y = box.y;
        cap(c, "W", x + key + gap, y, key, key, d.forward(), background, color, accent, s);
        y += key + gap;
        cap(c, "A", x, y, key, key, d.left(), background, color, accent, s);
        cap(c, "S", x + key + gap, y, key, key, d.back(), background, color, accent, s);
        cap(c, "D", x + 2 * (key + gap), y, key, key, d.right(), background, color, accent, s);
        y += key + gap;
        if (mouse) {
            int half = (w - gap) / 2;
            cap(c, "LMB", x, y, half, key, d.attack(), background, color, accent, s);
            cap(c, "RMB", x + half + gap, y, w - half - gap, key, d.use(), background, color, accent, s);
            y += key + gap;
        }
        if (space) cap(c, "___", x, y, w, 12 * s, d.jump(), background, color, accent, s);
        return box;
    }

    private static void cap(Canvas c, String label, int x, int y, int w, int h, boolean down,
            boolean background, int color, int accent, int s) {
        if (down || background) Draw.round(c, x, y, w, h, 3, down ? accent : 0x99101014);
        c.text(label, x + (w - c.textWidth(label, s)) / 2, y + (h - 8 * s) / 2, down ? Theme.ON_ACCENT : color, s);
    }

    private static Box armor(Canvas c, Store store, Module module, GameData d, int s,
            boolean background, int color) {
        if (d.armor().isEmpty()) return new Box(0, 0, 0, 0);
        int row = 18 * s;
        int w = 18 * s + 30 * s;
        int h = d.armor().size() * row + 2 * s;
        Box box = place(c, store, module, w, h);
        if (background) Draw.round(c, box.x, box.y, w, h, 3, 0x99101014);
        int y = box.y + s;
        for (GameData.Item item : d.armor()) {
            // Item icons keep their own 16 unit size.
            c.item(item.stack(), box.x + s + 8 * (s - 1), y + s + 8 * (s - 1));
            if (item.durability() >= 0) {
                c.text(Integer.toString(item.durability()), box.x + 20 * s, y + 5 * s, color, s);
            }
            y += row;
        }
        return box;
    }
}
