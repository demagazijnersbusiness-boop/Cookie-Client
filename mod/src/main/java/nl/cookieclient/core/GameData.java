package nl.cookieclient.core;

import java.util.List;

/** A snapshot of the game for the HUD. */
public record GameData(
        int fps, int ping, double x, double y, double z, float yaw,
        boolean forward, boolean left, boolean back, boolean right, boolean jump,
        boolean attack, boolean use, int leftCps, int rightCps,
        List<Item> armor, List<Effect> effects, long sessionSeconds, long memoryUsed, long memoryMax) {

    /** Durability is -1 for items that cannot break. */
    public record Item(Object stack, int durability) {}

    public record Effect(String name, int seconds) {}

    /** Example values for the HUD editor. */
    public static final GameData SAMPLE = new GameData(144, 23, 128.4, 64, -312.7, 90,
            true, false, false, false, false, true, false, 7, 2,
            List.of(new Item(null, 320), new Item(null, 410), new Item(null, 280), new Item(null, 190)),
            List.of(new Effect("Speed II", 83), new Effect("Night Vision", 421)),
            754, 1400, 4096);
}
