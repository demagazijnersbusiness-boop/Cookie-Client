package nl.cookieclient.core;

import java.util.List;

/** A built-in Crystal mod. Every module listed here really does something. */
public record Module(
        String id, String name, String description, Category category, boolean enabledByDefault,
        boolean hud, float defaultX, float defaultY, String icon, List<Option> options) {

    /** A setting of a module. Toggles store 0 or 1, choices store the index. */
    public record Option(String key, String label, Type type, double def, double min, double max,
            double step, List<String> choices) {
        public enum Type { TOGGLE, SLIDER, CHOICE }

        static Option toggle(String key, String label, boolean def) {
            return new Option(key, label, Type.TOGGLE, def ? 1 : 0, 0, 1, 1, List.of());
        }

        static Option slider(String key, String label, double def, double min, double max, double step) {
            return new Option(key, label, Type.SLIDER, def, min, max, step, List.of());
        }

        static Option choice(String key, String label, int def, String... choices) {
            return new Option(key, label, Type.CHOICE, def, 0, choices.length - 1, 1, List.of(choices));
        }

        public double clamp(double value) {
            if (Double.isNaN(value)) return def;
            double stepped = min + Math.round((value - min) / step) * step;
            return Math.clamp(stepped, min, max);
        }
    }
}
