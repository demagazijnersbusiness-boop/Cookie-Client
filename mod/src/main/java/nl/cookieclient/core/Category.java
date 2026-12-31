package nl.cookieclient.core;

public enum Category {
    PERFORMANCE("Performance"),
    HUD("HUD"),
    VISUAL("Visual"),
    UTILITY("Utility"),
    SOCIAL("Social"),
    INTERFACE("Interface"),
    WORLD("World");

    public final String label;

    Category(String label) {
        this.label = label;
    }
}
