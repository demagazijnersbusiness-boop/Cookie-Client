package nl.cookieclient.mc;

import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.realmsclient.RealmsMainScreen;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Locale;
import javax.imageio.ImageIO;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.client.gui.screens.options.SkinCustomizationScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import nl.cookieclient.core.Account;
import nl.cookieclient.core.Cookie;
import nl.cookieclient.core.Host;
import nl.cookieclient.core.Modules;
import nl.cookieclient.core.Store;

final class McHost implements Host {
    private final CookieClientMod mod;
    private final Account account;
    private final BufferedImage logo;
    private final BufferedImage art;
    private final BufferedImage plusLogo;

    McHost(CookieClientMod mod, Path config) {
        this.mod = mod;
        account = Account.load(config, Minecraft.getInstance().getUser().getName());
        logo = resource("/assets/cookieclient/textures/logo.png");
        plusLogo = resource("/assets/cookieclient/textures/logo_plus.png");
        art = resource("/assets/cookieclient/textures/art.jpg");
    }

    private static BufferedImage resource(String path) {
        try (InputStream in = McHost.class.getResourceAsStream(path)) {
            if (in != null) return ImageIO.read(in);
        } catch (IOException e) {
            CookieClientMod.LOG.warn("Missing resource {}", path, e);
        }
        return new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);
    }

    @Override
    public void open(Destination destination) {
        Minecraft minecraft = Minecraft.getInstance();
        Screen here = minecraft.gui.screen();
        switch (destination) {
            case SINGLEPLAYER -> minecraft.gui.setScreen(new SelectWorldScreen(here));
            case MULTIPLAYER -> minecraft.gui.setScreen(new JoinMultiplayerScreen(here));
            case REALMS -> minecraft.gui.setScreen(new RealmsMainScreen(here));
            case OPTIONS -> minecraft.gui.setScreen(new OptionsScreen(here, minecraft.options));
            case SKIN_LAYERS -> minecraft.gui.setScreen(new SkinCustomizationScreen(here, minecraft.options));
            case VANILLA_TITLE -> {
                mod.keepVanillaTitle = true;
                minecraft.gui.setScreen(new TitleScreen());
            }
            case QUIT -> minecraft.stop();
        }
    }

    @Override
    public void close() {
        Minecraft.getInstance().gui.setScreen(null);
    }

    @Override
    public boolean inWorld() {
        return Minecraft.getInstance().level != null;
    }

    @Override
    public String menuKeyName() {
        return mod.menuKey.getTranslatedKeyMessage().getString();
    }

    @Override
    public String zoomKeyName() {
        return mod.zoomKey.getTranslatedKeyMessage().getString();
    }

    @Override
    public void bindMenuKey(int rawKey) {
        mod.menuKey.setKey(InputConstants.Type.KEYBOARD.getOrCreate(rawKey));
        KeyMapping.resetMapping();
        Minecraft.getInstance().options.save();
    }

    @Override
    public void openFolder(Path folder) {
        try {
            Files.createDirectories(folder);
            // The system's own file manager, so no Minecraft method is needed.
            String os = System.getProperty("os.name").toLowerCase(Locale.ROOT);
            String opener = os.startsWith("windows") ? "explorer.exe" : os.startsWith("mac") ? "open" : "xdg-open";
            new ProcessBuilder(opener, folder.toAbsolutePath().toString()).start();
        } catch (IOException e) {
            CookieClientMod.LOG.warn("Could not open {}", folder, e);
        }
    }

    @Override
    public String gameVersion() {
        return FabricLoader.getInstance().getModContainer("minecraft")
                .map(m -> m.getMetadata().getVersion().getFriendlyString())
                .orElse("?");
    }

    @Override
    public Account account() {
        return account;
    }

    @Override
    public List<String> installedMods() {
        return FabricLoader.getInstance().getAllMods().stream()
                .filter(m -> m.getContainingMod().isEmpty())
                .map(m -> m.getMetadata())
                .filter(m -> !List.of("minecraft", "java", "fabricloader", "cookieclient").contains(m.getId()))
                .map(m -> m.getName() + " " + m.getVersion().getFriendlyString())
                .sorted(String.CASE_INSENSITIVE_ORDER)
                .toList();
    }

    @Override
    public BufferedImage logo() {
        return logo;
    }

    @Override
    public BufferedImage plusLogo() {
        return plusLogo;
    }

    @Override
    public Cookie cookie() {
        return mod.cookie;
    }

    @Override
    public boolean panorama() {
        return true;
    }

    @Override
    public BufferedImage art() {
        return art;
    }

    /** Some modules are Minecraft's own options: show what the game really uses. */
    void readOptions() {
        var options = Minecraft.getInstance().options;
        read("entityshadows", options.entityShadows().get());
        read("togglesprint", options.toggleSprint().get());
    }

    private void read(String id, boolean value) {
        Store.ModState state = mod.store.state(Modules.byId(id));
        if (state.enabled != value) {
            state.enabled = value;
            mod.store.saveProfile();
        }
    }

    @Override
    public void apply() {
        var options = Minecraft.getInstance().options;
        options.entityShadows().set(mod.store.enabled("entityshadows"));
        options.toggleSprint().set(mod.store.enabled("togglesprint"));
        options.save();
    }
}
