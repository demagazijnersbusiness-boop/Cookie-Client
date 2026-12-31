package nl.cookieclient.core;

import java.awt.image.BufferedImage;
import java.nio.file.Path;
import java.util.List;

/** What the menus need from the game. */
public interface Host {
    enum Destination { SINGLEPLAYER, MULTIPLAYER, REALMS, OPTIONS, SKIN_LAYERS, VANILLA_TITLE, QUIT }

    void open(Destination destination);

    /** Closes the Crystal menu and returns to the game. */
    void close();

    boolean inWorld();

    String menuKeyName();

    String zoomKeyName();

    /** Binds the menu key to the raw key code of the last key press. */
    void bindMenuKey(int rawKey);

    void openFolder(Path folder);

    String gameVersion();

    Account account();

    /** Other mods Fabric has loaded, as "name version". */
    List<String> installedMods();

    BufferedImage logo();

    BufferedImage art();

    /** True when the game itself draws its panorama behind the menus. */
    default boolean panorama() {
        return false;
    }

    BufferedImage plusLogo();

    Cookie cookie();

    /** Applies module settings that change Minecraft options. */
    void apply();
}
