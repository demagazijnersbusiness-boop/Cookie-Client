package nl.cookieclient.core;

import static nl.cookieclient.core.Module.Option.choice;
import static nl.cookieclient.core.Module.Option.slider;
import static nl.cookieclient.core.Module.Option.toggle;

import java.util.List;

/** The full list of built-in mods. Only fair quality-of-life features. */
public final class Modules {
    private Modules() {}

    private static final String GAUGE =
            "..####...#....#.#...#..##..#...##.##...#........########........";
    private static final String MOUSE =
            "..####...#.##.#..#.##.#..######..#....#..#....#..#....#...####..";
    private static final String KEYS =
            "...##......##.............##.##..##.##.........########.########";
    private static final String PIN =
            "..####...######..##..##..##..##...####....####.....##......##...";
    private static final String COMPASS =
            "..####...#...##.#...##.##..##..##.##...##.#....#.#....#...####..";
    private static final String SIGNAL =
            "...............#......##......##...##.##...##.##.##.##.##.##.##.";
    private static final String CLOCK =
            "..####...#.#..#.#..#...##..#...##..###.##......#.#....#...####..";
    private static final String SHIELD =
            "################################.######..######...####.....##.....";
    private static final String FLASK =
            "..####.....##......##.....#..#...#....#.########.########..####..";
    private static final String CHIP =
            "..#..#....####..########.######..######.########..####....#..#..";
    private static final String ZOOM =
            ".####...#....#..#....#..#....#..#....#...####.........##......##";
    private static final String RUN =
            "....##.....##....####...#.##.#....##.....#..#...#....#..#....##.";
    private static final String BELL =
            "...##.....####....####...######..######.########...........##...";
    private static final String EYE =
            "..........####..##....##.#.##.#..#.##.#.##....##..####..........";
    private static final String CHAT =
            "################.#....##.######################...##......#.....";
    private static final String SUN =
            "...#....#..#..#...###...###.####..###...#..#..#....#............";

    private static final Module.Option BACKGROUND = toggle("background", "Background box", true);
    private static final Module.Option SCALE = slider("scale", "Size", 1, 1, 3, 1);
    private static final Module.Option COLOR =
            choice("color", "Text colour", 0, "White", "Accent", "Green", "Blue");

    private static Module hud(String id, String name, String description, Category category,
            boolean on, float x, float y, String icon, Module.Option... extra) {
        var options = new java.util.ArrayList<>(List.of(BACKGROUND, SCALE, COLOR));
        options.addAll(List.of(extra));
        return new Module(id, name, description, category, on, true, x, y, icon, List.copyOf(options));
    }

    private static Module plain(String id, String name, String description, Category category,
            boolean on, String icon, Module.Option... options) {
        return new Module(id, name, description, category, on, false, 0, 0, icon, List.of(options));
    }

    /** Extra mods that need Crystal+. They only show what you can already see. */
    private static final java.util.Set<String> PLUS =
            java.util.Set.of("crosshair", "fpsgraph", "speed", "compass", "waypoint");

    public static boolean plusOnly(String id) {
        return PLUS.contains(id);
    }

    public static final List<Module> ALL = List.of(
            plain("crosshair", "Custom Crosshair", "Your own crosshair over the game's.", Category.VISUAL, false, ZOOM,
                    choice("style", "Shape", 0, "Cross", "Dot", "Box"), slider("size", "Size", 4, 2, 10, 1),
                    slider("gap", "Gap", 2, 0, 6, 1), choice("color", "Colour", 0, "White", "Accent", "Green", "Blue")),
            hud("fpsgraph", "FPS Graph", "Your frame rate over the last seconds.", Category.PERFORMANCE, false,
                    0.01f, 0.34f, GAUGE),
            hud("speed", "Speedometer", "How fast you move, in blocks per second.", Category.UTILITY, false,
                    0.5f, 0.80f, RUN),
            hud("compass", "Compass Bar", "A sliding compass at the top.", Category.WORLD, false, 0.5f, 0.07f, COMPASS),
            hud("waypoint", "Waypoint", "Save a spot and see distance and direction.", Category.WORLD, false,
                    0.5f, 0.14f, PIN),
            hud("fps", "FPS Counter", "Shows your frames per second.", Category.HUD, true, 0.01f, 0.02f, GAUGE),
            hud("cps", "CPS Counter", "Counts your own clicks per second.", Category.HUD, false, 0.01f, 0.08f, MOUSE),
            hud("keystrokes", "Keystrokes", "Lights up WASD, space and mouse buttons.", Category.HUD, false,
                    0.01f, 0.55f, KEYS, toggle("mouse", "Mouse buttons", true), toggle("space", "Space bar", true)),
            hud("coordinates", "Coordinates", "Your X, Y and Z position.", Category.WORLD, false, 0.01f, 0.14f, PIN,
                    toggle("chunk", "Show chunk", false)),
            hud("direction", "Direction", "The way you are facing.", Category.WORLD, false,
                    0.5f, 0.02f, COMPASS),
            hud("ping", "Ping", "Delay to the server.", Category.SOCIAL, false, 0.01f, 0.20f, SIGNAL),
            hud("clock", "Clock", "The real time from your PC.", Category.UTILITY, false, 0.99f, 0.02f, CLOCK,
                    choice("format", "Format", 0, "24 h", "12 h")),
            hud("session", "Playtime", "How long this session has lasted.", Category.UTILITY, false,
                    0.99f, 0.08f, CLOCK),
            hud("armor", "Armor Status", "Your gear with durability left.", Category.HUD, false,
                    0.99f, 0.60f, SHIELD),
            hud("effects", "Potion Effects", "Active effects and time left.", Category.HUD, false,
                    0.99f, 0.20f, FLASK),
            hud("memory", "Memory", "How much RAM Minecraft uses.", Category.PERFORMANCE, false,
                    0.01f, 0.26f, CHIP),
            plain("zoom", "Zoom", "Hold the zoom key (C).", Category.UTILITY, true, ZOOM,
                    slider("fov", "Zoom FOV", 30, 30, 60, 5)),
            plain("togglesprint", "Toggle Sprint", "Toggle sprint instead of holding it.",
                    Category.UTILITY, false, RUN),
            plain("entityshadows", "Entity Shadows", "Off saves work with many mobs.",
                    Category.PERFORMANCE, true, SUN),
            plain("mentions", "Name Mentions", "Tells you when chat says your name.",
                    Category.SOCIAL, true, CHAT),
            plain("notifications", "Notifications", "Small Crystal messages, top right.", Category.INTERFACE,
                    true, BELL),
            plain("animations", "Menu Animations", "Smooth Crystal menu transitions.", Category.VISUAL,
                    true, EYE),
            plain("mainmenu", "Crystal Main Menu", "Replaces the standard title screen.", Category.INTERFACE,
                    true, SUN));

    public static Module byId(String id) {
        for (Module module : ALL) {
            if (module.id().equals(id)) return module;
        }
        return null;
    }
}
