package nl.cookieclient.mc;

import com.mojang.blaze3d.platform.InputConstants;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.item.ItemStack;
import nl.cookieclient.core.Backgrounds;
import nl.cookieclient.core.Banner;
import nl.cookieclient.core.Cookie;
import nl.cookieclient.core.Cps;
import nl.cookieclient.core.GameData;
import nl.cookieclient.core.Hud;
import nl.cookieclient.core.Menu;
import nl.cookieclient.core.Store;
import nl.cookieclient.core.Theme;
import nl.cookieclient.core.Toasts;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class CookieClientMod implements ClientModInitializer {
    static final Logger LOG = LoggerFactory.getLogger("cookieclient");

    Store store;
    Cookie cookie;
    private long lastBeat;
    private long lastLookup;
    private long lastNews;
    McHost host;
    Backgrounds backgrounds;
    final Toasts toasts = new Toasts();
    KeyMapping menuKey;
    KeyMapping zoomKey;
    boolean keepVanillaTitle;

    private Path config;
    private final Cps leftClicks = new Cps();
    private final Cps rightClicks = new Cps();
    private int leftCps;
    private int rightCps;
    private final long started = System.currentTimeMillis();
    private Integer fovBeforeZoom;

    @Override
    public void onInitializeClient() {
        config = FabricLoader.getInstance().getConfigDir().resolve("cookieclient");
        store = new Store(config);
        cookie = new Cookie(config);
        Badges.cookie = cookie;
        backgrounds = new Backgrounds(config.resolve("backgrounds"));

        var category = KeyMapping.Category.register(Identifier.fromNamespaceAndPath("cookieclient", "keys"));
        menuKey = KeyMappingHelper.registerKeyMapping(new KeyMapping(
                "key.cookieclient.menu", InputConstants.Type.KEYBOARD, InputConstants.KEY_RSHIFT, category));
        zoomKey = KeyMappingHelper.registerKeyMapping(new KeyMapping(
                "key.cookieclient.zoom", InputConstants.Type.KEYBOARD, InputConstants.KEY_C, category));

        ClientTickEvents.END_CLIENT_TICK.register(this::tick);
        // Esc in a world: a button on the game's own pause screen opens the mod menu.
        ScreenEvents.AFTER_INIT.register((minecraft, screen, width, height) -> {
            // Without widgets it is the bare "paused" overlay (F3+Esc): leave it alone.
            if (!(screen instanceof PauseScreen) || Screens.getWidgets(screen).isEmpty()) return;
            Screens.getWidgets(screen).add(Button
                    .builder(Component.literal("\uE0C0 Crystal Mods"), button -> open(minecraft, Menu.Page.MODS))
                    .bounds(8, 8, 110, 20)
                    .build());
        });
        ClientLifecycleEvents.CLIENT_STOPPING.register(minecraft -> endZoom(minecraft));
        HudElementRegistry.addLast(Identifier.fromNamespaceAndPath("cookieclient", "hud"), this::drawHud);
        ClientReceiveMessageEvents.CHAT.register((message, signed, sender, type, time) -> {
            Minecraft minecraft = Minecraft.getInstance();
            if (minecraft.player == null || !store.enabled("mentions") || !store.enabled("notifications")) return;
            if (signed != null && signed.sender().equals(minecraft.player.getUUID())) return;
            String name = minecraft.getUser().getName();
            Pattern word = Pattern.compile("(?<![A-Za-z0-9_])" + Pattern.quote(name) + "(?![A-Za-z0-9_])",
                    Pattern.CASE_INSENSITIVE);
            String text = message.getString();
            if (word.matcher(text).find()) {
                toasts.add("You were mentioned", text, System.currentTimeMillis());
            }
        });
    }

    /** Created on first use: the game's user and options do not exist during mod loading. */
    private McHost host() {
        if (host == null) host = new McHost(this, config);
        return host;
    }

    boolean isMenuKey(int code) {
        return KeyMappingHelper.getBoundKeyOf(menuKey).getValue() == code;
    }

    private void open(Minecraft minecraft, Menu.Page page) {
        host();
        minecraft.gui.setScreen(new CookieScreen(this, page));
    }

    private void tick(Minecraft minecraft) {
        Screen screen = minecraft.gui.screen();
        if (minecraft.level != null) keepVanillaTitle = false;
        if (screen != null && screen.getClass() == TitleScreen.class && !keepVanillaTitle
                && store.enabled("mainmenu")) {
            open(minecraft, Menu.Page.HOME);
        }
        while (menuKey.consumeClick()) {
            if (minecraft.gui.screen() == null) open(minecraft, Menu.Page.MODS);
        }
        zoom(minecraft);
        service(minecraft);
    }

    /** Playing time once a minute, name badges every fifteen seconds. */
    private void service(Minecraft minecraft) {
        long now = System.currentTimeMillis();
        if (now - lastBeat >= 60_000) {
            lastBeat = now;
            var server = minecraft.getCurrentServer();
            cookie.beat(minecraft.level != null, server == null ? "" : server.ip);
        }
        if (now - lastNews >= 15_000) {
            lastNews = now;
            cookie.news();
        }
        if (now - lastLookup >= 15_000 && minecraft.player != null && minecraft.getConnection() != null) {
            lastLookup = now;
            Badges.self = minecraft.player.getUUID();
            cookie.lookup(minecraft.getConnection().getOnlinePlayers().stream()
                    .map(info -> info.getProfile().id()).toList());
        }
    }

    private void zoom(Minecraft minecraft) {
        boolean wanted = store.enabled("zoom") && minecraft.gui.screen() == null && zoomKey.isDown();
        if (wanted && fovBeforeZoom == null) {
            fovBeforeZoom = minecraft.options.fov().get();
            minecraft.options.fov().set((int) store.option("zoom", "fov"));
        } else if (!wanted) {
            endZoom(minecraft);
        }
    }

    private void endZoom(Minecraft minecraft) {
        if (fovBeforeZoom != null) {
            minecraft.options.fov().set(fovBeforeZoom);
            fovBeforeZoom = null;
        }
    }

    private void drawHud(GuiGraphicsExtractor graphics) {
        Minecraft minecraft = Minecraft.getInstance();
        long now = System.currentTimeMillis();
        leftCps = leftClicks.update(minecraft.options.keyAttack.isDown(), now);
        rightCps = rightClicks.update(minecraft.options.keyUse.isDown(), now);
        if (minecraft.player == null || minecraft.gui.screen() instanceof CookieScreen
                || minecraft.getDebugOverlay().showDebugScreen()) {
            return;
        }
        McCanvas canvas = McCanvas.begin(graphics, store.settings().uiSize);
        Hud.draw(canvas, store, gameData(), cookie.plus());
        Banner.draw(canvas, cookie, toasts, Theme.accent(store.settings().accent), now);
        toasts.draw(canvas, Theme.accent(store.settings().accent), store.enabled("animations"), now);
        canvas.end();
    }

    GameData gameData() {
        Minecraft minecraft = Minecraft.getInstance();
        LocalPlayer player = minecraft.player;
        if (player == null) return GameData.SAMPLE;

        var armor = new ArrayList<GameData.Item>();
        for (EquipmentSlot slot : List.of(EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS,
                EquipmentSlot.FEET, EquipmentSlot.MAINHAND)) {
            ItemStack stack = player.getItemBySlot(slot);
            if (stack.isEmpty()) continue;
            armor.add(new GameData.Item(stack,
                    stack.isDamageableItem() ? stack.getMaxDamage() - stack.getDamageValue() : -1));
        }
        var effects = new ArrayList<GameData.Effect>();
        for (MobEffectInstance effect : player.getActiveEffects()) {
            String name = effect.getEffect().value().getDisplayName().getString();
            if (effect.getAmplifier() > 0) name += " " + (effect.getAmplifier() + 1);
            effects.add(new GameData.Effect(name,
                    effect.isInfiniteDuration() ? -1 : effect.getDuration() / 20));
        }
        int ping = -1;
        if (minecraft.getConnection() != null) {
            PlayerInfo info = minecraft.getConnection().getPlayerInfo(player.getUUID());
            if (info != null) ping = info.getLatency();
        }
        var options = minecraft.options;
        Runtime runtime = Runtime.getRuntime();
        return new GameData(minecraft.getFps(), ping, player.getX(), player.getY(), player.getZ(),
                player.getYRot(), options.keyUp.isDown(), options.keyLeft.isDown(), options.keyDown.isDown(),
                options.keyRight.isDown(), options.keyJump.isDown(), options.keyAttack.isDown(),
                options.keyUse.isDown(), leftCps, rightCps, armor, effects,
                (System.currentTimeMillis() - started) / 1000,
                (runtime.totalMemory() - runtime.freeMemory()) >> 20, runtime.maxMemory() >> 20);
    }
}
