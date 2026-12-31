package nl.cookieclient.core;

import java.awt.image.BufferedImage;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import javax.imageio.ImageIO;

/** Plain-Java tests of everything that does not need Minecraft. */
public final class CoreTest {
    private static int passed;

    private static void check(boolean condition, String what) {
        if (!condition) throw new AssertionError(what);
        passed++;
    }

    static final class FakeHost implements Host {
        final List<Destination> opened = new ArrayList<>();
        final Account account;
        final BufferedImage logo;
        final BufferedImage art;
        boolean inWorld;
        boolean closed;
        int bound = -1;
        int applied;

        FakeHost(Account account, Path assets) throws Exception {
            this.account = account;
            logo = ImageIO.read(assets.resolve("icons/cookie.png").toFile());
            art = ImageIO.read(assets.resolve("art/hero.jpg").toFile());
        }

        public void open(Destination d) { opened.add(d); }
        public void close() { closed = true; }
        public boolean inWorld() { return inWorld; }
        public String menuKeyName() { return "Right Shift"; }
        public String zoomKeyName() { return "C"; }
        public void bindMenuKey(int raw) { bound = raw; }
        public void openFolder(Path folder) { }
        public String gameVersion() { return "26.4"; }
        public Account account() { return account; }
        public List<String> installedMods() { return List.of("Sodium 0.9.0", "Lithium 0.20.0"); }
        public BufferedImage logo() { return logo; }
        public BufferedImage art() { return art; }
        public BufferedImage plusLogo() { return logo; }
        public Cookie cookie() { return service; }
        Cookie service = new Cookie();
        public void apply() { applied++; }
    }

    /** A made-up 64×64 skin, only for tests. */
    static BufferedImage testSkin() {
        BufferedImage skin = new BufferedImage(64, 64, BufferedImage.TYPE_INT_ARGB);
        var g = skin.createGraphics();
        int[][] parts = {{0, 0, 32, 16, 0xC68E6A}, {16, 16, 24, 16, 0x3E7A8C}, {40, 16, 16, 16, 0xC68E6A},
            {32, 48, 16, 16, 0xC68E6A}, {0, 16, 16, 16, 0x3A3F66}, {16, 48, 16, 16, 0x3A3F66}};
        for (int[] p : parts) {
            g.setColor(new java.awt.Color(p[4]));
            g.fillRect(p[0], p[1], p[2], p[3]);
        }
        g.setColor(new java.awt.Color(0x4A2E1C));
        g.fillRect(8, 8, 8, 2);
        g.fillRect(24, 8, 8, 8);
        g.setColor(java.awt.Color.WHITE);
        g.fillRect(9, 12, 2, 1);
        g.fillRect(13, 12, 2, 1);
        g.dispose();
        return skin;
    }

    public static void main(String[] args) throws Exception {
        Path assets = Path.of(args[0]);
        Path shots = Path.of(args[1]);
        Path temp = Files.createTempDirectory("cookie");
        Files.createDirectories(shots);

        storage(temp.resolve("a"));
        account(temp.resolve("b"));
        misc();
        menus(temp.resolve("c"), assets, shots);
        System.out.println(passed + " checks passed");
    }

    static void storage(Path dir) throws Exception {
        Store store = new Store(dir);
        Module fps = Modules.byId("fps");
        Module cps = Modules.byId("cps");
        check(store.enabled("fps") && !store.enabled("cps"), "defaults");
        store.setEnabled(cps, true);
        store.setOption(fps, fps.options().get(1), 99);
        check(store.option("fps", "scale") == 3, "value is clamped");
        store.toggleFavorite("cps");

        Store again = new Store(dir);
        check(again.enabled("cps"), "toggle survives a restart");
        check(again.option("fps", "scale") == 3, "option survives a restart");
        check(again.settings().favorites.contains("cps"), "favorite survives a restart");

        check(again.create("PvP"), "create");
        check(!again.create("pvp"), "names are unique without case");
        check(!again.create("../x"), "path names are refused");
        check(!again.create(" "), "blank names are refused");
        again.setEnabled(cps, false);
        check(again.switchTo("Default") && again.enabled("cps"), "profiles are separate");
        check(again.switchTo("PvP") && !again.enabled("cps"), "switching back");
        check(again.rename("Bouwen") && again.profiles().equals(List.of("Bouwen", "Default")), "rename");
        again.reset(fps);
        check(again.option("fps", "scale") == 1, "reset one module");
        again.resetAll();
        check(!again.enabled("cps"), "reset all");

        again.switchTo("Default");
        Path exported = again.export();
        check(exported != null && Files.exists(exported), "export");
        Files.createDirectories(dir.resolve("import"));
        Files.copy(exported, dir.resolve("import/Vriend.json"));
        check(again.importable().equals(List.of("Vriend")), "import list");
        check(again.importProfile("Vriend") && again.enabled("cps"), "import");
        Files.writeString(dir.resolve("import/Raar.json"),
                "{\"mods\":{\"killaura\":{\"enabled\":true},\"fps\":{\"enabled\":true,\"x\":99,\"options\":{\"scale\":-5}}}}");
        check(again.importProfile("Raar"), "foreign file");
        check(again.option("fps", "scale") == 1, "foreign values are clamped");
        check(again.state(fps).x == 1f, "foreign position is clamped");
        check(!Files.readString(dir.resolve("profiles/Raar.json")).contains("killaura"), "unknown mods dropped");
        check(again.delete() && !again.profiles().contains("Raar"), "delete");

        Files.writeString(dir.resolve("settings.json"), "{ not json");
        Store broken = new Store(dir);
        check(broken.takeWarning() != null, "broken file is reported");
        check(Files.exists(dir.resolve("settings.json.broken")), "broken file is kept");
    }

    static void account(Path dir) throws Exception {
        Files.createDirectories(dir);
        check(!Account.load(dir, "Marlon").verified(), "no files");
        Files.writeString(dir.resolve("account.json"), "{\"name\":\"Marlon\",\"slim\":true}");
        ImageIO.write(testSkin(), "png", dir.resolve("skin.png").toFile());
        Account account = Account.load(dir, "Marlon");
        check(account.verified() && account.slim() && account.skin() != null, "skin loads");
        check(Account.load(dir, "Iemand").skin() == null, "never another player's skin");
        Files.writeString(dir.resolve("skin.png"), "not a png");
        check(Account.load(dir, "Marlon").skin() == null, "bad skin is ignored");
    }

    static void misc() {
        Cps cps = new Cps();
        check(cps.update(true, 0) == 1, "press");
        check(cps.update(true, 10) == 1, "holding is one click");
        cps.update(false, 20);
        check(cps.update(true, 30) == 2, "second click");
        check(cps.update(false, 1500) == 0, "expires");
        var two = new BufferedImage(2, 1, BufferedImage.TYPE_INT_ARGB);
        two.setRGB(0, 0, 0xFFFF0000);
        check(Pictures.resize(two, 1, 1).getRGB(0, 0) == 0x7FFF0000, "no dark edges");
        var big = Pictures.resize(two, 4, 2);
        check(big.getRGB(1, 1) == 0xFFFF0000 && big.getRGB(2, 0) == 0, "enlarge keeps pixels");
        check(Modules.ALL.stream().map(Module::id).distinct().count() == Modules.ALL.size(), "unique ids");
        check(Modules.ALL.stream().allMatch(m -> m.icon().length() >= 60), "icons");
    }

    private static final int W = 960;
    private static final int H = 540;

    private static AwtCanvas frame(Menu menu, double mx, double my, long time, int w, int h) {
        AwtCanvas canvas = new AwtCanvas(w, h, 2);
        menu.draw(canvas, mx, my, time, GameData.SAMPLE);
        return canvas;
    }

    private static void save(AwtCanvas c, Path file) throws Exception {
        ImageIO.write(c.out, "png", file.toFile());
    }

    /** Clicks the middle of a control where the last frame drew it. */
    private static boolean click(Menu menu, String label) {
        menu.go(Menu.Page.HOME);
        frame(menu, 0, 0, 100_000, W, H);
        int[] r = menu.targets.get(label);
        if (r == null) return false;
        menu.press(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        menu.release();
        return true;
    }

    private static void waitFor(java.util.function.BooleanSupplier done, String what) throws Exception {
        for (int i = 0; i < 100 && !done.getAsBoolean(); i++) Thread.sleep(50);
        check(done.getAsBoolean(), what);
    }

    static void cookieServer(Menu menu, FakeHost host, Store store, Path dir, Path shots) throws Exception {
        check(Cookie.allowed("https://x.example") && Cookie.allowed("http://127.0.0.1:8787")
                && !Cookie.allowed("http://example.org") && !Cookie.allowed("http://localhost.evil.com"),
                "only https or this PC");
        Cookie cookie = new Cookie(dir);
        host.service = cookie;
        cookie.beat(false, "");
        waitFor(cookie::connected, "connected");
        check(!cookie.plus(), "no plus yet");
        String[] answer = new String[1];
        cookie.redeem("welcome", e -> answer[0] = e == null ? "ok" : e);
        waitFor(() -> "ok".equals(answer[0]), "code");
        cookie.buyPlus(e -> answer[0] = e == null ? "bought" : e);
        waitFor(cookie::plus, "Crystal+");
        var me = java.util.UUID.fromString("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa");
        cookie.beat(true, "mc.example.net");
        cookie.lookup(List.of(me));
        waitFor(() -> "plus".equals(cookie.badge(me)), "badge");
        host.inWorld = false;
        cookie.news();
        waitFor(() -> cookie.banner(290_000) != null, "announcement");
        check(cookie.banner(290_000).role().equals("owner") && cookie.banner(290_000).by().equals("itsscapy"),
                "from the owner");
        check("itsscapy gave you 25 crystals!".equals(cookie.nextMessage()) && cookie.nextMessage() == null,
                "gift message");
        cookie.news();
        Thread.sleep(400);
        check(cookie.nextMessage() == null, "a gift is shown once");
        menu.go(Menu.Page.HOME);
        frame(menu, 0, 0, 290_000, W, H);
        save(frame(menu, 0, 0, 295_000, W, H), shots.resolve("announcement.png"));
        check(cookie.banner(310_000) == null, "announcement goes away");
        menu.go(Menu.Page.SOCIAL);
        frame(menu, 0, 0, 300_000, W, H);
        save(frame(menu, 0, 0, 305_000, W, H), shots.resolve("social.png"));
        menu.go(Menu.Page.HOME);
        frame(menu, 0, 0, 310_000, W, H);
        save(frame(menu, 0, 0, 315_000, W, H), shots.resolve("home-plus.png"));
        for (String id : new String[] {"crosshair", "fpsgraph", "speed", "compass", "waypoint"}) {
            store.setEnabled(Modules.byId(id), true);
        }
        AwtCanvas game = new AwtCanvas(W, H, 2);
        game.rect(0, 0, W, H, 0xFF5A7FA8);
        Hud.draw(game, store, GameData.SAMPLE, true);
        save(game, shots.resolve("hud-plus.png"));
    }

    static void menus(Path dir, Path assets, Path shots) throws Exception {
        Store store = new Store(dir);
        Account account = new Account("Marlon", true, false, testSkin(), null);
        FakeHost host = new FakeHost(account, assets);
        Menu menu = new Menu(store, host, new Toasts(), new Backgrounds(dir.resolve("backgrounds")), Menu.Page.HOME);

        frame(menu, 0, 0, 1000, W, H);
        save(frame(menu, 0, 0, 5000, W, H), shots.resolve("home.png"));

        Host.Destination[] want = {Host.Destination.SINGLEPLAYER, Host.Destination.MULTIPLAYER,
            Host.Destination.REALMS, Host.Destination.OPTIONS, Host.Destination.VANILLA_TITLE,
            Host.Destination.QUIT, Host.Destination.QUIT};
        String[] labels = {"Singleplayer", "Multiplayer", "Realms", "Options", "Standard menu", "Quit Game",
            "Close"};
        for (int i = 0; i < want.length; i++) {
            check(click(menu, labels[i]) && host.opened.size() == 1 && host.opened.removeLast() == want[i],
                    labels[i] + " button");
        }
        check(click(menu, "Mods") && menu.page() == Menu.Page.MODS, "mods button");

        // Half way through opening a tab: the animation and its popup.
        menu.go(Menu.Page.HOME);
        frame(menu, 0, 0, 108_000, W, H);
        menu.go(Menu.Page.MODS);
        save(frame(menu, 0, 0, 108_140, W, H), shots.resolve("switching.png"));
        save(frame(menu, 400, 200, 110_000, W, H), shots.resolve("mods.png"));

        menu.press(400, 96 + 0);
        frame(menu, 0, 0, 120_000, W, H);
        // Search: focus the field, then type.
        int wx = (W - 760) / 2;
        int wy = (H - 440) / 2;
        frame(menu, 0, 0, 121_000, W, H);
        menu.press(wx + 130, wy + 45);
        menu.type("zoom");
        check(menu.visible().size() == 1 && menu.visible().getFirst().id().equals("zoom"), "search");
        menu.key(Key.BACKSPACE, 0);
        check(menu.visible().size() == 1, "partial search");
        for (int i = 0; i < 8; i++) menu.key(Key.BACKSPACE, 0);
        check(menu.visible().size() == Modules.ALL.size(), "cleared search");
        menu.key(Key.ESCAPE, 0);

        // Category filter "HUD" is the second category chip.
        frame(menu, 0, 0, 130_000, W, H);
        menu.press(wx + 30, wy + 36 + 19 * 3 + 6);
        check(menu.visible().stream().allMatch(m -> m.category() == Category.HUD) && menu.visible().size() > 2,
                "category filter");

        // First card's switch really changes the stored state.
        Module first = menu.visible().getFirst();
        boolean before = store.state(first).enabled;
        int cx = wx + 116;
        int cardW = (760 - 124 - 4 - 2 * 6) / 3;
        int cardH = 66;
        int applied = host.applied;
        frame(menu, 0, 0, 131_000, W, H);
        menu.press(cx + cardW - 22, wy + 62 + cardH - 14);
        check(store.state(first).enabled != before, "switch changes state");
        check(host.applied == applied + 1, "game is told");
        check(new Store(dir).state(first).enabled != before, "switch is saved");

        // Open the settings panel of that card.
        frame(menu, 0, 0, 140_000, W, H);
        menu.press(cx + 60, wy + 62 + 30);
        save(frame(menu, 500, 250, 150_000, W, H), shots.resolve("mod-settings.png"));

        menu.key(Key.ESCAPE, 0);
        menu.go(Menu.Page.SETTINGS);
        frame(menu, 0, 0, 160_000, W, H);
        save(frame(menu, 0, 0, 165_000, W, H), shots.resolve("settings.png"));
        menu.press(wx + 40, wy + 38 + 19 + 6); // Toetsen
        frame(menu, 0, 0, 166_000, W, H);
        menu.press(wx + 122 + (760 - 134) - 60, wy + 38 + 8);
        menu.key(Key.OTHER, 1234);
        check(host.bound == 1234, "key rebinding");
        frame(menu, 0, 0, 167_000, W, H);
        menu.press(wx + 40, wy + 38 + 38 + 6); // Profielen
        frame(menu, 0, 0, 168_000, W, H);
        menu.press(wx + 122 + 30, wy + 38 + 13 + 21 + 4 + 8);
        menu.type("Bouwen");
        menu.key(Key.ENTER, 0);
        check(store.settings().profile.equals("Bouwen"), "profile created from the menu");
        frame(menu, 0, 0, 169_000, W, H);
        save(frame(menu, 0, 0, 169_500, W, H), shots.resolve("profiles.png"));

        menu.go(Menu.Page.COSMETICS);
        frame(menu, 0, 0, 180_000, W, H);
        save(frame(menu, 0, 0, 185_000, W, H), shots.resolve("cosmetics.png"));

        // In a world: ESC and the menu key close it.
        host.inWorld = true;
        menu.go(Menu.Page.MODS);
        menu.key(Key.MENU, 0);
        check(host.closed, "menu key closes in a world");

        // HUD editor: drag the FPS box.
        host.inWorld = false;
        for (String id : new String[] {"fps", "keystrokes", "coordinates", "armor", "effects", "cps"}) {
            store.setEnabled(Modules.byId(id), true);
        }
        menu.go(Menu.Page.HUD_EDITOR);
        frame(menu, 0, 0, 190_000, W, H);
        save(frame(menu, 0, 0, 195_000, W, H), shots.resolve("hud.png"));
        Module fps = Modules.byId("fps");
        store.reset(fps);
        frame(menu, 0, 0, 196_000, W, H);
        menu.press(14, 16);
        menu.drag(500, 100);
        menu.release();
        check(new Store(dir).state(fps).x > 0.4f, "dragged position is saved");

        // Against a real Crystal server, started by test-core.sh.
        String service = System.getenv("COOKIE_TEST_DIR");
        if (service != null) cookieServer(menu, host, store, Path.of(service), shots);

        // The smallest supported window.
        menu.go(Menu.Page.HOME);
        frame(menu, 0, 0, 200_000, 640, 360);
        save(frame(menu, 0, 0, 205_000, 640, 360), shots.resolve("home-small.png"));
        menu.go(Menu.Page.MODS);
        frame(menu, 0, 0, 210_000, 640, 360);
        save(frame(menu, 0, 0, 215_000, 640, 360), shots.resolve("mods-small.png"));
    }
}
