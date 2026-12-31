package nl.cookieclient.core;

/** Crystal Client colours. The accent can be changed in the settings. */
public final class Theme {
    public static final int BG = 0xFF110D1A;
    public static final int PANEL = 0xF0150F22;
    public static final int CARD = 0xEE211834;
    public static final int CARD_HOVER = 0xF5302348;
    public static final int BORDER = 0xFF43325F;
    public static final int TEXT = 0xFFF5F0FF;
    public static final int MUTED = 0xFFA79BC0;
    public static final int ON_ACCENT = 0xFF170A2C;
    public static final int SUCCESS = 0xFF46CC78;
    public static final int DANGER = 0xFFF0605C;
    public static final int GOLD = 0xFFFFC933;

    /** Same names as in the launcher; all but the first unlock in the event pass. */
    public static final String[] ACCENTS = {"Crystal", "Mint", "Berry", "Sky", "Gold"};
    private static final int[] ACCENT_VALUES = {0xFFB57BFF, 0xFF58D6A9, 0xFFE86494, 0xFF5CACF5, 0xFFFFC933};

    private Theme() {}

    public static int accent(int index) {
        return ACCENT_VALUES[Math.floorMod(index, ACCENT_VALUES.length)];
    }

    public static int alpha(int argb, float factor) {
        int a = Math.round((argb >>> 24) * Math.clamp(factor, 0f, 1f));
        return (argb & 0x00FFFFFF) | (a << 24);
    }

    public static int mix(int from, int to, float t) {
        t = Math.clamp(t, 0f, 1f);
        int out = 0;
        for (int shift = 0; shift < 32; shift += 8) {
            int a = (from >>> shift) & 255;
            int b = (to >>> shift) & 255;
            out |= Math.round(a + (b - a) * t) << shift;
        }
        return out;
    }
}
