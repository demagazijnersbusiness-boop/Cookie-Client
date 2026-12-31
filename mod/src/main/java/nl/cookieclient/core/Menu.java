package nl.cookieclient.core;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BiConsumer;

/** All Crystal menus: the main menu, mod library, cosmetics, settings and HUD editor. */
public final class Menu {
    public enum Page { HOME, MODS, COSMETICS, SETTINGS, HUD_EDITOR, SOCIAL }

    private record Hit(int x, int y, int w, int h, BiConsumer<Double, Double> press,
            BiConsumer<Double, Double> drag) {
        boolean contains(double px, double py) {
            return px >= x && py >= y && px < x + w && py < y + h;
        }
    }

    private enum Field { NONE, SEARCH, PROFILE, CODE }

    private final Store store;
    private final Host host;
    private final Toasts toasts;
    private final Backgrounds backgrounds;

    private Page page;
    private Page previous = Page.HOME;
    private Canvas c;
    private long now;
    private long last;
    private long opened;
    private double mouseX;
    private double mouseY;

    private final List<Hit> hits = new ArrayList<>();
    /** Where each labelled control was drawn last frame, as x, y, w, h. */
    final Map<String, int[]> targets = new HashMap<>();
    private final Map<String, Float> anim = new HashMap<>();
    private int[] clip;
    private BiConsumer<Double, Double> dragging;

    private Field field = Field.NONE;
    private String search = "";
    private String profileName = "";
    private Category category;
    private boolean favoritesOnly;
    private boolean installedOnly;
    private Module selected;
    private int settingsTab;
    private double scroll;
    private double scrollMax;
    private boolean capturing;
    private String code = "";
    private GameData data = GameData.SAMPLE;
    private String tooltip;
    /** Written by the service thread, shown on the next frame. */
    private volatile String reply;
    private String confirm = "";

    public Menu(Store store, Host host, Toasts toasts, Backgrounds backgrounds, Page start) {
        this.store = store;
        this.host = host;
        this.toasts = toasts;
        this.backgrounds = backgrounds;
        this.page = start;
    }

    public Page page() {
        return page;
    }

    /** True while a text field has focus, so the game can turn text input on. */
    public boolean typing() {
        return field != Field.NONE;
    }

    public void go(Page next) {
        previous = page == Page.HUD_EDITOR ? Page.MODS : page;
        page = next;
        scroll = 0;
        selected = null;
        field = Field.NONE;
        capturing = false;
        confirm = "";
        opened = now;
        announce(switch (next) {
            case MODS -> "Mods";
            case COSMETICS -> "Wardrobe";
            case SETTINGS -> "Settings";
            case SOCIAL -> "Crystal+ & Friends";
            case HUD_EDITOR -> "Edit HUD";
            case HOME -> null;
        });
    }

    private String popup;
    private long popupAt;
    private long switched;
    private int[] frame;

    /** Starts the tab animation and, with a name, the popup that says where you are. */
    private void announce(String name) {
        switched = now;
        popup = name;
        popupAt = now;
    }

    /** 0 to 1, shooting a little past 1 on the way: the "pop". */
    private static float pop(float t) {
        float u = t - 1;
        return 1 + 2.7f * u * u * u + 1.7f * u * u;
    }

    /** New tab content fades in under a sweeping light, with a burst of crystals. */
    private void transition() {
        if (!animate()) return;
        float t = (now - switched) / 320f;
        if (frame != null && t >= 0 && t < 1) {
            int x = frame[0];
            int y = frame[1];
            int w = frame[2];
            int h = frame[3];
            float fade = (1 - t) * (1 - t);
            c.rect(x + 2, y + 34, w - 4, h - 36, Theme.alpha(Theme.PANEL | 0xFF000000, 0.95f * fade));
            int sweep = x + Math.round((w - 60) * t);
            for (int i = 0; i < 6; i++) {
                c.rect(sweep + i * 10, y + 1, 10, 2, Theme.alpha(accent(), (1 - t) * (i + 1) / 6f));
            }
            for (int i = 0; i < 14; i++) {
                double angle = i * Math.PI * 2 / 14;
                int r = 8 + Math.round(46 * t);
                int px = x + 21 + (int) (Math.cos(angle) * r * 1.4);
                int py = y + 19 + (int) (Math.sin(angle) * r);
                int size = i % 3 == 0 ? 3 : 2;
                c.rect(px, py, size, size, Theme.alpha(0xFFD9B0FF, 1 - t));
            }
        }
        float age = (now - popupAt) / 1000f;
        if (popup != null && age >= 0 && age < 1.2f) {
            float in = pop(Math.min(1, age / 0.25f));
            float out = Math.clamp((1.2f - age) / 0.25f, 0f, 1f);
            int w = c.textWidth(popup, 1) + 34;
            int x = (c.width() - w) / 2;
            int y = c.height() - Math.round(30 * in * out) + 2;
            Draw.card(c, x, y, w, 22, 11, 0xF0201438, accent());
            c.image("logo", host.logo(), x + 7, y + 3, 16, 16);
            c.text(popup, x + 27, y + 7, Theme.TEXT, 1);
        }
    }

    private int accent() {
        return Theme.accent(accentIndex());
    }

    /** A locked accent falls back to Cookie. */
    private int accentIndex() {
        int index = Math.floorMod(store.settings().accent, Theme.ACCENTS.length);
        boolean unknown = !host.cookie().connected();
        return unknown || host.cookie().owns(Theme.ACCENTS[index]) ? index : 0;
    }

    private boolean animate() {
        return store.enabled("animations");
    }

    private void notify(String title, String text) {
        if (store.enabled("notifications")) toasts.add(title, text, now);
    }

    /** Eases a named value towards its target. */
    private float ease(String id, float target) {
        float value = anim.getOrDefault(id, target);
        if (animate()) {
            value += (target - value) * Math.min(1f, (now - last) / 70f);
        } else {
            value = target;
        }
        anim.put(id, value);
        return value;
    }

    // ---- input ----

    private void hit(int x, int y, int w, int h, Runnable action) {
        hit(x, y, w, h, (px, py) -> action.run(), null);
    }

    private void hit(int x, int y, int w, int h, BiConsumer<Double, Double> press,
            BiConsumer<Double, Double> drag) {
        if (clip != null) {
            int x2 = Math.min(x + w, clip[0] + clip[2]);
            int y2 = Math.min(y + h, clip[1] + clip[3]);
            x = Math.max(x, clip[0]);
            y = Math.max(y, clip[1]);
            w = x2 - x;
            h = y2 - y;
        }
        if (w > 0 && h > 0) hits.add(new Hit(x, y, w, h, press, drag));
    }

    private boolean hover(int x, int y, int w, int h) {
        boolean inClip = clip == null || (mouseX >= clip[0] && mouseY >= clip[1]
                && mouseX < clip[0] + clip[2] && mouseY < clip[1] + clip[3]);
        return inClip && mouseX >= x && mouseY >= y && mouseX < x + w && mouseY < y + h;
    }

    public boolean press(double x, double y) {
        field = Field.NONE;
        for (int i = hits.size() - 1; i >= 0; i--) {
            Hit h = hits.get(i);
            if (h.contains(x, y)) {
                dragging = h.drag;
                h.press.accept(x, y);
                return true;
            }
        }
        return false;
    }

    public void drag(double x, double y) {
        if (dragging != null) dragging.accept(x, y);
    }

    public void release() {
        if (dragging != null) {
            dragging = null;
            store.saveProfile();
        }
    }

    public void scroll(double amount) {
        scroll = Math.clamp(scroll - amount * 24, 0, scrollMax);
    }

    public void type(String text) {
        if (field == Field.NONE || capturing) return;
        for (char ch : text.toCharArray()) {
            if (ch < 32 || ch == 127) continue;
            if (field == Field.SEARCH && search.length() < 30) {
                search += ch;
                scroll = 0;
            } else if (field == Field.CODE && code.length() < 32 && ch != ' ') {
                code += ch;
            } else if (field == Field.PROFILE && profileName.length() < 24
                    && (Character.isLetterOrDigit(ch) || ch == ' ' || ch == '-' || ch == '_')) {
                profileName += ch;
            }
        }
    }

    public void key(Key key, int raw) {
        if (capturing) {
            capturing = false;
            if (key != Key.ESCAPE) {
                host.bindMenuKey(raw);
                notify("Key changed", "Mod menu: " + host.menuKeyName());
            }
            return;
        }
        switch (key) {
            case BACKSPACE -> {
                if (field == Field.CODE && !code.isEmpty()) code = code.substring(0, code.length() - 1);
                if (field == Field.SEARCH && !search.isEmpty()) search = search.substring(0, search.length() - 1);
                if (field == Field.PROFILE && !profileName.isEmpty()) {
                    profileName = profileName.substring(0, profileName.length() - 1);
                }
            }
            case ENTER -> {
                if (field == Field.PROFILE) createProfile();
                if (field == Field.CODE) redeem();
                field = Field.NONE;
            }
            case ESCAPE -> {
                if (field != Field.NONE) {
                    field = Field.NONE;
                } else if (selected != null) {
                    selected = null;
                } else if (page == Page.HUD_EDITOR) {
                    go(Page.MODS);
                } else if (host.inWorld()) {
                    host.close();
                } else if (page != Page.HOME) {
                    go(Page.HOME);
                }
            }
            case MENU -> {
                if (field == Field.NONE) {
                    if (host.inWorld()) host.close();
                    else go(page == Page.MODS ? Page.HOME : Page.MODS);
                }
            }
            default -> { }
        }
    }

    // ---- widgets ----

    private void button(String label, int x, int y, int w, int h, boolean primary, Runnable action) {
        boolean over = hover(x, y, w, h);
        float t = ease("button/" + label + x + "/" + y, over ? 1 : 0);
        int fill = primary ? Theme.mix(accent(), 0xFFFFFFFF, t * 0.18f) : Theme.mix(Theme.CARD, Theme.CARD_HOVER, t);
        Draw.card(c, x, y, w, h, 6, fill, Theme.mix(primary ? fill : Theme.BORDER, accent(), t));
        Draw.centered(c, Draw.fit(c, label, w - 6, 1), x + w / 2, y + (h - 8) / 2,
                primary ? Theme.ON_ACCENT : Theme.TEXT, 1);
        hit(x, y, w, h, action);
    }

    private void toggle(String id, int x, int y, boolean on, Runnable action) {
        float t = ease("toggle/" + id, on ? 1 : 0);
        Draw.round(c, x, y, 28, 14, 7, Theme.mix(0xFF453A5C, accent(), t));
        Draw.round(c, x + 2 + Math.round(14 * t), y + 2, 10, 10, 5, Theme.mix(0xFFC3B6DC, 0xFFFFFFFF, t));
        hit(x - 3, y - 3, 34, 20, action);
    }

    private void textField(Field which, String value, String placeholder, int x, int y, int w) {
        boolean focus = field == which;
        Draw.card(c, x, y, w, 20, 5, 0xF0140F0C, focus ? accent() : Theme.BORDER);
        String shown = value.isEmpty() && !focus ? placeholder : value + (focus && now / 500 % 2 == 0 ? "_" : "");
        c.text(Draw.fit(c, shown, w - 12, 1), x + 7, y + 6, value.isEmpty() && !focus ? Theme.MUTED : Theme.TEXT, 1);
        hit(x, y, w, 20, () -> field = which);
    }

    private void chip(String label, boolean active, int x, int y, int w, Runnable action) {
        boolean over = hover(x, y, w, 17);
        if (active) Draw.round(c, x, y, w, 17, 5, accent());
        else if (over) Draw.round(c, x, y, w, 17, 5, Theme.CARD_HOVER);
        c.text(Draw.fit(c, label, w - 10, 1), x + 7, y + 5, active ? Theme.ON_ACCENT : Theme.TEXT, 1);
        hit(x, y, w, 17, action);
    }

    private void star(int x, int y, boolean on) {
        Draw.icon(c, "...##......##...########.######...####...######..##....#........#",
                x, y, 1, on ? accent() : 0xFF554773);
    }

    // ---- frame ----

    public void draw(Canvas canvas, double mx, double my, long time, GameData snapshot) {
        c = canvas;
        data = snapshot;
        tooltip = null;
        mouseX = mx;
        mouseY = my;
        now = time;
        if (opened == 0) opened = time;
        if (last == 0) last = time;
        hits.clear();
        targets.clear();
        frame = null;
        clip = null;

        if (page == Page.HUD_EDITOR) {
            hudEditor();
        } else {
            if (host.inWorld()) {
                c.rect(0, 0, c.width(), c.height(), 0xA80A0706);
            } else {
                Store.Settings s = store.settings();
                // Theme 0 is the game's own panorama, drawn before this menu.
                boolean vanilla = s.theme == 0 && host.panorama();
                if (!vanilla) backgrounds.draw(c, s.theme, s.customBackground, host.art(), time, animate());
                int shade = page == Page.HOME ? (vanilla ? 0x00000000 : 0x300A0612) : 0x900A0612;
                c.rect(0, 0, c.width(), c.height(), shade);
            }
            switch (page) {
                case HOME -> home();
                case MODS -> mods();
                case COSMETICS -> cosmetics();
                case SETTINGS -> settings();
                case SOCIAL -> social();
                default -> { }
            }
        }
        transition();
        if (tooltip != null) {
            int width = c.textWidth(tooltip, 1) + 10;
            int tx = Math.min((int) mouseX - width - 6, c.width() - width - 2);
            Draw.card(c, Math.max(2, tx), (int) mouseY - 8, width, 16, 4, Theme.PANEL, Theme.BORDER);
            c.text(tooltip, Math.max(2, tx) + 5, (int) mouseY - 4, Theme.TEXT, 1);
        }
        Banner.draw(c, host.cookie(), toasts, accent(), now);
        String result = reply;
        if (result != null) {
            reply = null;
            toasts.add("Crystal Client", result, now);
        }
        String warning = store.takeWarning();
        if (warning != null) toasts.add("Crystal Client", warning, now);
        toasts.draw(c, accent(), animate(), time);
        last = time;
    }

    /** Slide-in offset for a freshly opened page. */
    private int slide() {
        if (!animate()) return 0;
        float t = Math.clamp((now - opened) / 320f, 0f, 1f);
        return Math.round((1 - pop(t)) * 34);
    }

    private static final String HANGER =
            "...##......##.......#......##.....#..#...#....#.########........";
    private static final String GRID =
            "###..####.#..#.####..###........###..####.#..#.####..###........";
    private static final String STAR =
            "...##......##...########.######...####...######..##....#........#";
    private static final String PEOPLE =
            ".##..##..##..##.........########################................";
    private static final String GEAR =
            "...##....#.##.#..######.###..######..###.######..#.##.#....##...";

    /** Text with extra room between the letters, centred on {@code cx}. */
    private void spaced(String text, int cx, int y, int color, int scale, int gap) {
        int width = -gap;
        for (int i = 0; i < text.length(); i++) width += c.textWidth(text.substring(i, i + 1), scale) + gap;
        int x = cx - width / 2;
        for (int i = 0; i < text.length(); i++) {
            String letter = text.substring(i, i + 1);
            c.text(letter, x, y, color, scale);
            x += c.textWidth(letter, scale) + gap;
        }
    }

    private void menuButton(String label, int x, int y, int w, int h, Runnable action) {
        targets.put(label, new int[] {x, y, w, h});
        float t = ease("menu/" + label, hover(x, y, w, h) ? 1 : 0);
        Draw.card(c, x, y, w, h, 4, Theme.mix(0xA0150C26, 0xD0341E5C, t),
                Theme.mix(Theme.alpha(accent(), 0.7f), 0xFFFFFFFF, t * 0.6f));
        spaced(label.toUpperCase(java.util.Locale.ROOT), x + w / 2, y + (h - 8) / 2, 0xFFF4ECFF, 1, 2);
        hit(x, y, w, h, action);
    }

    private void iconButton(String icon, String label, int x, int y, Runnable action) {
        targets.put(label, new int[] {x, y, 24, 24});
        boolean over = hover(x, y, 24, 24);
        float t = ease("icon/" + label, over ? 1 : 0);
        Draw.card(c, x, y, 24, 24, 5, Theme.mix(0xA0150C26, 0xD0341E5C, t),
                Theme.mix(Theme.alpha(accent(), 0.6f), 0xFFFFFFFF, t * 0.6f));
        Draw.icon(c, icon, x + 4, y + 4, 2, 0xFFF4ECFF);
        if (over) {
            int w = c.textWidth(label, 1) + 12;
            Draw.round(c, x + 12 - w / 2, y - 19, w, 15, 3, 0xF0150C26);
            Draw.centered(c, label, x + 12, y - 15, Theme.TEXT, 1);
        }
        hit(x, y, 24, 24, action);
    }

    /** Small crystals of light drifting upwards. */
    private void sparks() {
        if (!animate()) return;
        int w = Math.max(1, c.width());
        int h = c.height() + 20;
        double t = now / 1000.0;
        for (int i = 0; i < 40; i++) {
            int y = h - 10 - (int) Math.floorMod((long) (i * 97 + t * (4 + i % 7)), (long) h);
            int x = Math.floorMod(i * 7919 + (int) (Math.sin(t * 0.5 + i) * 9), w);
            float glow = 0.3f + 0.3f * (float) Math.sin(t * 1.7 + i * 2.1);
            int size = i % 9 == 0 ? 3 : i % 3 == 0 ? 2 : 1;
            c.rect(x, y, size, size, Theme.alpha(0xFFCFA0FF, glow));
        }
    }

    private static final String SLIDERS =
            ".#......########.#...........#..########.....#....#.............";
    private static final String BACK =
            "..............#..#####..#....#..#...........##...######.........";

    /** Logo and three buttons in the middle, everything else in the corners. */
    private void home() {
        int w = c.width();
        int h = c.height();
        int slide = slide();
        boolean plus = host.cookie().plus();
        Draw.vertical(c, 0, h - h / 4, w, h / 4, 0x00080412, 0xA0080412);
        sparks();

        int logo = h >= 400 ? 72 : 48;
        int top = Math.max(34, (h - (logo + 36 + 104)) / 2 - 10) + slide;
        int cx = w / 2;
        float pulse = animate() ? 0.5f + 0.5f * (float) Math.sin(now / 700.0) : 0.5f;
        for (int ring = 3; ring >= 1; ring--) {
            int r = logo / 2 + ring * 5;
            Draw.round(c, cx - r, top + logo / 2 - r, 2 * r, 2 * r, r,
                    Theme.alpha(accent(), 0.05f + 0.025f * pulse));
        }
        c.image(plus ? "logo_plus" : "logo", plus ? host.plusLogo() : host.logo(),
                cx - logo / 2, top, logo, logo);
        spaced("CRYSTAL CLIENT", cx + 1, top + logo + 9, 0xA0000000, 2, 3);
        spaced("CRYSTAL CLIENT", cx, top + logo + 8, 0xFFFFFFFF, 2, 3);
        int bw = 210;
        int x = cx - bw / 2;
        int y = top + logo + 36;
        menuButton("Singleplayer", x, y, bw, 21, () -> host.open(Host.Destination.SINGLEPLAYER));
        menuButton("Multiplayer", x, y += 26, bw, 21, () -> host.open(Host.Destination.MULTIPLAYER));
        menuButton("Realms", x, y += 26, bw, 21, () -> host.open(Host.Destination.REALMS));
        menuButton("Quit Game", x, y + 26, bw, 21, () -> host.open(Host.Destination.QUIT));

        int dock = h - 40;
        int ix = cx - (7 * 30 - 6) / 2;
        iconButton(GRID, "Mods", ix, dock, () -> go(Page.MODS));
        iconButton(HANGER, "Wardrobe", ix += 30, dock, () -> go(Page.COSMETICS));
        iconButton(STAR, "Crystal+, pass and codes", ix += 30, dock, this::openSocial);
        iconButton(PEOPLE, "Friends", ix += 30, dock, this::openSocial);
        iconButton(GEAR, "Settings", ix += 30, dock, () -> go(Page.SETTINGS));
        iconButton(SLIDERS, "Options", ix += 30, dock, () -> host.open(Host.Destination.OPTIONS));
        iconButton(BACK, "Standard menu", ix + 30, dock, () -> host.open(Host.Destination.VANILLA_TITLE));

        profileChip(8, 8);
        targets.put("Close", new int[] {w - 28, 8, 20, 20});
        float q = ease("quit", hover(w - 28, 8, 20, 20) ? 1 : 0);
        Draw.round(c, w - 28, 8, 20, 20, 4, Theme.mix(0xA0150C26, 0xF0B0392E, q));
        Draw.icon(c, "#......#.#....#...#..#.....##......##.....#..#...#....#.#......#", w - 22, 14, 1,
                0xFFFFFFFF);
        hit(w - 28, 8, 20, 20, () -> host.open(Host.Destination.QUIT));

        if (host.cookie().connected()) {
            String crystals = host.cookie().number("cookies") + " crystals";
            int cw = c.textWidth(crystals, 1) + 32;
            Draw.card(c, w - cw - 34, 8, cw, 20, 5, 0xA0150C26, Theme.alpha(accent(), 0.6f));
            c.image("logo", host.logo(), w - cw - 30, 10, 16, 16);
            c.text(crystals, w - cw - 10, 14, Theme.TEXT, 1);
            hit(w - cw - 34, 8, cw, 20, this::openSocial);
        }

        c.text("Crystal Client 2.3  •  Minecraft " + host.gameVersion(), 8, h - 12, 0xC0F4ECFF, 1);
        String legal = "Not affiliated with Mojang or Microsoft";
        // Only where it does not run into the icon row.
        if (w >= 660) c.text(legal, w - 8 - c.textWidth(legal, 1), h - 12, 0x90F4ECFF, 1);
    }

    private void profileChip(int x, int y) {
        Account account = host.account();
        String role = host.cookie().role();
        String status = !role.isEmpty() ? role.toUpperCase(java.util.Locale.ROOT)
                : account.verified() ? "Signed in" : "Start from the launcher";
        int w = 40 + Math.max(c.textWidth(account.name(), 1), c.textWidth(status, 1));
        targets.put("Profile", new int[] {x, y, w, 28});
        float t = ease("chip", hover(x, y, w, 28) ? 1 : 0);
        Draw.card(c, x, y, w, 28, 5, Theme.mix(0xA0150C26, 0xD0341E5C, t), Theme.alpha(accent(), 0.6f));
        if (account.skin() != null) {
            SkinPainter.head(c, account.skin(), x + 6, y + 6, 2);
        } else {
            Draw.round(c, x + 6, y + 6, 16, 16, 3, Theme.CARD_HOVER);
        }
        c.text(account.name(), x + 30, y + 6, Theme.TEXT, 1);
        c.text(status, x + 30, y + 16,
                !role.isEmpty() ? Theme.GOLD : account.verified() ? Theme.SUCCESS : Theme.MUTED, 1);
        hit(x, y, w, 28, () -> go(Page.COSMETICS));
    }

    private void openSocial() {
        go(Page.SOCIAL);
        host.cookie().refreshFriends();
    }

    private void redeem() {
        if (code.isBlank()) return;
        host.cookie().redeem(code.strip(), error -> reply = error == null ? "Code redeemed!" : error);
        code = "";
    }

    private void social() {
        int[] win = window("Crystal+");
        int x = win[0] + 12;
        int y = win[1] + 40;
        int w = win[2] - 24;
        Cookie cookie = host.cookie();
        if (!cookie.connected()) {
            c.text(Draw.fit(c, cookie.problem(), w, 1), x, y, Theme.MUTED, 1);
            return;
        }
        int left = w / 2 - 6;
        Draw.card(c, x, y, left, 92, 8, Theme.CARD, Theme.GOLD);
        c.image("logo_plus", host.plusLogo(), x + 8, y + 8, 40, 40);
        c.text(cookie.number("cookies") + " crystals", x + 56, y + 12, Theme.TEXT, 2);
        c.text(cookie.plus() ? "Crystal+ is active" : "Crystal+: 50 crystals, 30 days",
                x + 56, y + 36, cookie.plus() ? Theme.SUCCESS : Theme.MUTED, 1);
        c.text(Draw.fit(c, "Today " + cookie.number("today") + "/" + cookie.number("daily_cap")
                + ", next in " + cookie.number("next_cookie_minutes") + " min", left - 16, 1),
                x + 8, y + 52, Theme.MUTED, 1);
        button(cookie.plus() ? "Add 30 days" : "Get Crystal+", x + 8, y + 66, left - 16, 20, true,
                () -> cookie.buyPlus(error -> reply = error == null ? "Crystal+ activated!" : error));

        int py = y + 100;
        Draw.card(c, x, py, left, 52, 8, Theme.CARD, Theme.BORDER);
        c.text("2027 Event Pass", x + 8, py + 8, Theme.TEXT, 1);
        if (cookie.passOpen()) {
            int per = Math.max(1, cookie.pass("xp_per_tier"));
            c.text("Tier " + cookie.pass("tier") + ". Claim rewards in the launcher.", x + 8, py + 20,
                    Theme.MUTED, 1);
            Draw.round(c, x + 8, py + 36, left - 16, 6, 3, Theme.BORDER);
            c.rect(x + 8, py + 36, (left - 16) * (cookie.pass("xp") % per) / per, 6, Theme.GOLD);
        } else {
            c.text("Starts January 1, 2027.", x + 8, py + 22, Theme.MUTED, 1);
        }

        int ry = py + 62;
        textField(Field.CODE, code, "Redeem a code...", x, ry, left - 70);
        button("Redeem", x + left - 64, ry, 64, 20, true, this::redeem);

        int fx = x + left + 12;
        c.text("Friends", fx, y, accent(), 1);
        var friends = cookie.friends();
        if (friends.isEmpty()) c.text("Add friends in the launcher.", fx, y + 14, Theme.MUTED, 1);
        int row = y + 14;
        for (var friend : friends) {
            if (row > win[1] + win[3] - 30) break;
            Draw.round(c, fx, row, left, 24, 5, Theme.CARD);
            Draw.round(c, fx + 6, row + 9, 6, 6, 3, friend.online() ? Theme.SUCCESS : Theme.BORDER);
            c.image(friend.plus() ? "logo_plus" : "logo", friend.plus() ? host.plusLogo() : host.logo(),
                    fx + 16, row + 5, 14, 14);
            c.text(Draw.fit(c, friend.name(), left - 40, 1), fx + 34, row + 3, Theme.TEXT, 1);
            String status = friend.state().equals("request") ? "wants to be your friend"
                    : friend.state().equals("sent") ? "request sent"
                    : !friend.online() ? "offline" : friend.server().isEmpty() ? "online" : friend.server();
            c.text(Draw.fit(c, status, left - 40, 1), fx + 34, row + 13, Theme.MUTED, 1);
            row += 28;
        }
    }

    /** The window shared by the other pages. Returns x, y, w, h. */
    private int[] window(String title) {
        int w = Math.min(c.width() - 24, 760);
        int h = Math.min(c.height() - 20, 440);
        int x = (c.width() - w) / 2;
        int y = (c.height() - h) / 2 + slide();
        frame = new int[] {x, y, w, h};
        Draw.card(c, x, y, w, h, 10, Theme.PANEL, Theme.BORDER);
        c.image("logo", host.logo(), x + 10, y + 8, 22, 22);
        c.text(title, x + 38, y + 12, Theme.TEXT, 2);
        button(host.inWorld() ? "Close" : "Back", x + w - 66, y + 9, 56, 19, false, () -> {
            if (host.inWorld()) host.close();
            else go(Page.HOME);
        });
        return new int[] {x, y, w, h};
    }

    private void clip(int x, int y, int w, int h) {
        clip = new int[] {x, y, w, h};
        c.pushClip(x, y, w, h);
    }

    private void unclip(int contentHeight) {
        scrollMax = Math.max(0, contentHeight - clip[3]);
        scroll = Math.min(scroll, scrollMax);
        if (scrollMax > 0) {
            int bar = Math.max(16, clip[3] * clip[3] / contentHeight);
            c.rect(clip[0] + clip[2] - 2, clip[1] + (int) ((clip[3] - bar) * scroll / scrollMax), 2, bar, accent());
        }
        c.popClip();
        clip = null;
    }

    // ---- mod library ----

    List<Module> visible() {
        String query = search.strip().toLowerCase();
        var favorites = store.settings().favorites;
        return Modules.ALL.stream()
                .filter(m -> category == null || m.category() == category)
                .filter(m -> !favoritesOnly || favorites.contains(m.id()))
                .filter(m -> query.isEmpty() || (m.name() + " " + m.description() + " " + m.category().label)
                        .toLowerCase().contains(query))
                .sorted((a, b) -> Boolean.compare(favorites.contains(b.id()), favorites.contains(a.id())))
                .toList();
    }

    private void filter(Category next, boolean favorites, boolean installed) {
        announce(installed ? "Installed" : favorites ? "Favourites" : next == null ? "All mods" : next.label);
        category = next;
        favoritesOnly = favorites;
        installedOnly = installed;
        selected = null;
        scroll = 0;
    }

    private void mods() {
        int[] win = window("Mods");
        int x = win[0];
        int y = win[1];
        int w = win[2];
        int h = win[3];

        int side = 100;
        int sy = y + 36;
        chip("All mods", category == null && !favoritesOnly && !installedOnly, x + 8, sy, side,
                () -> filter(null, false, false));
        chip("Favourites", favoritesOnly, x + 8, sy += 19, side, () -> filter(null, true, false));
        for (Category each : Category.values()) {
            chip(each.label, category == each, x + 8, sy += 19, side, () -> filter(each, false, false));
        }
        chip("Installed", installedOnly, x + 8, sy + 19, side, () -> filter(null, false, true));
        button("Edit HUD", x + 8, y + h - 27, side, 19, true, () -> go(Page.HUD_EDITOR));

        int cx = x + side + 16;
        int cw = w - side - 24;
        textField(Field.SEARCH, search, "Search mods...", cx, y + 36, cw - 130);
        button("Profile: " + store.settings().profile, cx + cw - 124, y + 36, 124, 20, false, () -> {
            go(Page.SETTINGS);
            settingsTab = 2;
        });

        int top = y + 62;
        int height = h - 70;
        if (installedOnly) {
            installed(cx, top, cw, height);
            return;
        }
        int panel = selected == null ? 0 : Math.min(190, cw / 2);
        int gridWidth = cw - (panel == 0 ? 0 : panel + 8);
        List<Module> list = visible();
        int columns = Math.max(1, gridWidth / 160);
        int cardW = (gridWidth - 4 - (columns - 1) * 6) / columns;
        int cardH = 66;
        clip(cx, top, gridWidth, height);
        if (list.isEmpty()) {
            c.text(favoritesOnly ? "No favourites yet: click a star." : "No mods found.",
                    cx + 4, top + 8, Theme.MUTED, 1);
        }
        for (int i = 0; i < list.size(); i++) {
            int mx = cx + (i % columns) * (cardW + 6);
            int my = top + (i / columns) * (cardH + 6) - (int) scroll;
            if (my + cardH >= top && my < top + height) card(list.get(i), mx, my, cardW, cardH);
        }
        unclip((list.size() + columns - 1) / columns * (cardH + 6));
        if (selected != null) options(selected, cx + gridWidth + 8, top, panel, height);
    }

    private void card(Module m, int x, int y, int w, int h) {
        boolean locked = locked(m);
        boolean on = store.state(m).enabled && !locked;
        float t = ease("card/" + m.id(), hover(x, y, w, h) ? 1 : 0);
        Draw.card(c, x, y, w, h, 7, Theme.mix(Theme.CARD, Theme.CARD_HOVER, t),
                m == selected ? accent() : Theme.mix(Theme.BORDER, accent(), on ? 0.55f : t * 0.4f));
        hit(x, y, w, h, () -> selected = m);
        Draw.icon(c, m.icon(), x + 8, y + 8, 2, on ? accent() : Theme.MUTED);
        c.text(Draw.fit(c, m.name(), w - 46, 1), x + 30, y + 8, Theme.TEXT, 1);
        c.text(m.category().label, x + 30, y + 18, Theme.MUTED, 1);
        star(x + w - 14, y + 7, store.settings().favorites.contains(m.id()));
        hit(x + w - 18, y + 3, 16, 16, () -> store.toggleFavorite(m.id()));
        var lines = Draw.wrap(c, m.description(), w - 50, 2);
        for (int i = 0; i < lines.size(); i++) c.text(lines.get(i), x + 8, y + 38 + i * 10, Theme.MUTED, 1);
        if (locked) {
            c.image("logo_plus", host.plusLogo(), x + w - 22, y + h - 22, 16, 16);
        } else {
            toggle(m.id(), x + w - 36, y + h - 21, on, () -> setEnabled(m, !store.state(m).enabled));
        }
    }

    private boolean locked(Module module) {
        return Modules.plusOnly(module.id()) && !host.cookie().plus();
    }

    private void setEnabled(Module module, boolean on) {
        store.setEnabled(module, on);
        host.apply();
        notify(module.name(), on ? "Enabled" : "Disabled");
    }

    private void options(Module m, int x, int y, int w, int h) {
        Draw.card(c, x, y, w, h, 7, Theme.CARD, accent());
        c.text(Draw.fit(c, m.name(), w - 30, 1), x + 8, y + 8, accent(), 1);
        button("x", x + w - 20, y + 4, 15, 15, false, () -> selected = null);
        c.text(locked(m) ? "Needs Crystal+" : "Built in, " + host.gameVersion(), x + 8, y + 20,
                locked(m) ? Theme.GOLD : Theme.SUCCESS, 1);
        int oy = y + 34;
        for (String line : Draw.wrap(c, m.description(), w - 16, 3)) {
            c.text(line, x + 8, oy, Theme.MUTED, 1);
            oy += 10;
        }
        clip(x + 2, oy + 3, w - 4, Math.max(10, y + h - 26 - oy - 3));
        // The list shares the page scroll position only when the grid is short.
        int row = oy + 5;
        for (Module.Option option : m.options()) {
            double value = store.option(m.id(), option.key());
            c.text(Draw.fit(c, option.label(), w - 90, 1), x + 8, row + 4, Theme.TEXT, 1);
            switch (option.type()) {
                case TOGGLE -> toggle(m.id() + "/" + option.key(), x + w - 36, row + 1, value > 0,
                        () -> change(m, option, value > 0 ? 0 : 1));
                case CHOICE -> button(option.choices().get((int) value), x + w - 66, row, 58, 16, false,
                        () -> change(m, option, (value + 1) % option.choices().size()));
                case SLIDER -> {
                    int sx = x + w - 70;
                    int sw = 44;
                    double fraction = (value - option.min()) / (option.max() - option.min());
                    c.rect(sx, row + 7, sw, 2, Theme.BORDER);
                    c.rect(sx, row + 7, (int) (sw * fraction), 2, accent());
                    Draw.round(c, sx + (int) (sw * fraction) - 3, row + 4, 7, 8, 3, Theme.TEXT);
                    c.text(Integer.toString((int) value), sx + sw + 7, row + 4, Theme.MUTED, 1);
                    BiConsumer<Double, Double> set = (px, py) -> change(m, option,
                            option.min() + Math.clamp((px - sx) / sw, 0, 1) * (option.max() - option.min()));
                    hit(sx - 4, row, sw + 8, 16, set, set);
                }
            }
            row += 19;
        }
        if (m.id().equals("waypoint") && !locked(m)) {
            button("Set waypoint here", x + 8, row, w - 16, 17, true, () -> {
                Store.Settings settings = store.settings();
                if (!host.inWorld()) {
                    notify("Waypoint", "Open this in a world first.");
                    return;
                }
                settings.waypoint = true;
                settings.waypointX = data.x();
                settings.waypointZ = data.z();
                store.saveSettings();
                notify("Waypoint", "Saved.");
            });
            button("Clear waypoint", x + 8, row + 21, w - 16, 17, false, () -> {
                store.settings().waypoint = false;
                store.saveSettings();
            });
        }
        c.popClip();
        clip = null;
        button("Reset to default", x + 8, y + h - 22, w - 16, 17, false, () -> {
            store.reset(m);
            host.apply();
            notify(m.name(), "Defaults restored");
        });
    }

    private void change(Module module, Module.Option option, double value) {
        store.setOption(module, option, value);
        host.apply();
    }

    private void installed(int x, int y, int w, int h) {
        List<String> mods = host.installedMods();
        c.text("Other mods here. Add or disable them in the launcher.",
                x + 2, y, Theme.MUTED, 1);
        clip(x, y + 14, w, h - 14);
        int row = y + 14 - (int) scroll;
        for (String mod : mods) {
            Draw.round(c, x, row, w - 6, 18, 5, Theme.CARD);
            c.text(Draw.fit(c, mod, w - 90, 1), x + 8, row + 5, Theme.TEXT, 1);
            c.text("Loaded", x + w - 56, row + 5, Theme.SUCCESS, 1);
            row += 21;
        }
        if (mods.isEmpty()) c.text("No other mods loaded.", x + 4, row + 4, Theme.MUTED, 1);
        unclip(mods.size() * 21);
    }

    // ---- cosmetics ----

    private void cosmetics() {
        int[] win = window("Wardrobe");
        int x = win[0];
        int y = win[1];
        int w = win[2];
        Account account = host.account();
        int size = win[3] >= 380 ? 7 : 6;
        int boxH = 32 * size + 36;
        String[] sides = {"Front", "Back"};
        for (int i = 0; i < 2; i++) {
            int bx = x + 12 + i * (16 * size + 30);
            int bw = 16 * size + 22;
            Draw.card(c, bx, y + 38, bw, boxH, 8, Theme.CARD, Theme.BORDER);
            if (account.skin() != null) {
                SkinPainter.body(c, account.skin(), account.slim(), i == 1, bx + 11, y + 46, size);
                if (i == 1 && account.cape() != null) {
                    SkinPainter.cape(c, account.cape(), bx + 11 + 3 * size, y + 46 + 8 * size, size);
                }
            } else {
                Draw.centered(c, "No skin", bx + bw / 2, y + 38 + boxH / 2, Theme.MUTED, 1);
            }
            Draw.centered(c, sides[i], bx + bw / 2, y + 38 + boxH - 14, Theme.MUTED, 1);
        }
        int tx = x + 12 + 2 * (16 * size + 30) + 6;
        int tw = x + w - 12 - tx;
        c.text(Draw.fit(c, account.name(), tw, 2), tx, y + 42, Theme.TEXT, 2);
        String[] info = {
            account.skin() == null ? "Start from the launcher to load your skin."
                    : "Model: " + (account.slim() ? "Slim (Alex)" : "Classic (Steve)"),
            account.cape() == null ? "No active cape." : "Your cape shows on the back view.",
            "Change skin and cape in the launcher's Wardrobe.",
        };
        int ty = y + 66;
        for (String text : info) {
            for (String line : Draw.wrap(c, text, tw, 3)) {
                c.text(line, tx, ty, Theme.MUTED, 1);
                ty += 10;
            }
            ty += 4;
        }
        button("Skin layers", tx, ty + 4, Math.min(tw, 150), 20, true,
                () -> host.open(Host.Destination.SKIN_LAYERS));
    }

    // ---- settings ----

    private void createProfile() {
        if (store.create(profileName.strip())) {
            notify("Profile created", profileName.strip());
            profileName = "";
            host.apply();
        } else {
            notify("That did not work", "Pick a new name (letters and numbers).");
        }
    }

    /** Destructive buttons need a second click. */
    private void confirmButton(String id, String label, int x, int y, int w, Runnable action) {
        button(confirm.equals(id) ? "Are you sure?" : label, x, y, w, 18, false, () -> {
            if (confirm.equals(id)) {
                confirm = "";
                action.run();
                host.apply();
            } else {
                confirm = id;
            }
        });
    }

    private void settings() {
        int[] win = window("Settings");
        int x = win[0];
        int y = win[1];
        int w = win[2];
        int h = win[3];
        String[] tabs = {"Look", "Keys", "Profiles"};
        for (int i = 0; i < tabs.length; i++) {
            int tab = i;
            chip(tabs[i], settingsTab == i, x + 8, y + 38 + i * 19, 100, () -> {
                announce(tabs[tab]);
                settingsTab = tab;
                scroll = 0;
                confirm = "";
            });
        }
        button("Game options", x + 8, y + h - 27, 100, 19, false, () -> host.open(Host.Destination.OPTIONS));
        int cx = x + 122;
        int cw = w - 134;
        clip(cx, y + 36, cw + 4, h - 44);
        int top = y + 38 - (int) scroll;
        int end = switch (settingsTab) {
            case 1 -> keys(cx, top, cw);
            case 2 -> profiles(cx, top, cw);
            default -> looks(cx, top, cw);
        };
        unclip(end - top + 8);
    }

    private int looks(int x, int y, int w) {
        Store.Settings s = store.settings();
        c.text("Main menu background", x, y, accent(), 1);
        y += 13;
        int bw = (w - 12) / 3;
        for (int i = 0; i < Backgrounds.THEMES.length; i++) {
            int theme = i;
            button(Backgrounds.THEMES[i], x + (i % 3) * (bw + 6), y + (i / 3) * 24, bw, 19, s.theme == i, () -> {
                s.theme = theme;
                store.saveSettings();
            });
        }
        y += 52;
        if (s.theme == Backgrounds.CUSTOM) {
            List<String> images = backgrounds.images();
            if (images.isEmpty()) {
                c.text("Put a .png or .jpg in the folder and pick it here.", x, y, Theme.MUTED, 1);
                y += 14;
            }
            for (String image : images.stream().limit(8).toList()) {
                button(image, x, y, Math.min(w, 220), 17, image.equals(s.customBackground), () -> {
                    s.customBackground = image;
                    store.saveSettings();
                });
                y += 20;
            }
            button("Open folder", x, y, 100, 18, false, () -> host.openFolder(backgrounds.dir()));
            y += 26;
        }
        c.text("Accent colour", x, y, accent(), 1);
        y += 13;
        for (int i = 0; i < Theme.ACCENTS.length; i++) {
            int index = i;
            int sw = (w - 24) / 5;
            boolean owned = host.cookie().owns(Theme.ACCENTS[i]);
            button(Theme.ACCENTS[i] + (owned ? "" : " (pass)"), x + i * (sw + 6), y, sw, 19, accentIndex() == i, () -> {
                if (!owned) {
                    notify("Locked", "Unlock this colour in the event pass.");
                    return;
                }
                s.accent = index;
                store.saveSettings();
            });
        }
        y += 30;
        c.text("Size of Crystal menus and HUD", x, y + 5, Theme.TEXT, 1);
        String[] sizes = {"Small", "Auto", "Large"};
        button(sizes[Math.clamp(s.uiSize + 1, 0, 2)], x + w - 66, y, 60, 18, false, () -> {
            s.uiSize = s.uiSize >= 1 ? -1 : s.uiSize + 1;
            store.saveSettings();
        });
        y += 24;
        for (String id : new String[] {"animations", "notifications", "mainmenu"}) {
            Module module = Modules.byId(id);
            c.text(module.name(), x, y + 3, Theme.TEXT, 1);
            toggle("setting/" + id, x + w - 34, y, store.state(module).enabled,
                    () -> setEnabled(module, !store.state(module).enabled));
            y += 20;
        }
        return y;
    }

    private int keys(int x, int y, int w) {
        c.text("Open mod menu", x, y + 5, Theme.TEXT, 1);
        button(capturing ? "Press a key..." : host.menuKeyName(), x + w - 126, y, 120, 19, capturing,
                () -> capturing = true);
        y += 28;
        c.text("Zoom", x, y, Theme.TEXT, 1);
        c.text(host.zoomKeyName(), x + w - 6 - c.textWidth(host.zoomKeyName(), 1), y, Theme.MUTED, 1);
        y += 16;
        for (String line : Draw.wrap(c, "Change other keys in Options > Controls > Crystal Client.",
                w, 3)) {
            c.text(line, x, y, Theme.MUTED, 1);
            y += 10;
        }
        return y;
    }

    private int profiles(int x, int y, int w) {
        c.text("Mod profiles (per installation)", x, y, accent(), 1);
        y += 13;
        for (String name : store.profiles()) {
            boolean active = name.equals(store.settings().profile);
            button(name, x, y, Math.min(w, 220), 18, active, () -> {
                store.switchTo(name);
                host.apply();
                notify("Profile", name);
            });
            y += 21;
        }
        y += 4;
        textField(Field.PROFILE, profileName, "New profile name", x, y, w - 190);
        button("New", x + w - 184, y, 88, 20, true, this::createProfile);
        button("Rename", x + w - 90, y, 84, 20, false, () -> {
            if (store.rename(profileName.strip())) {
                notify("Profile renamed", profileName.strip());
                profileName = "";
            } else {
                notify("That did not work", "Type a new name first.");
            }
        });
        y += 28;
        int bw = (w - 12) / 3;
        confirmButton("reset", "Reset all", x, y, bw, () -> {
            store.resetAll();
            notify("Profile", "Defaults restored");
        });
        confirmButton("delete", "Delete", x + bw + 6, y, bw, () -> {
            if (store.delete()) notify("Profile deleted", store.settings().profile + " is now active");
            else notify("That did not work", "The last profile stays.");
        });
        button("Export", x + 2 * (bw + 6), y, bw, 18, false, () -> {
            var file = store.export();
            if (file != null) notify("Exported", file.getFileName().toString());
        });
        y += 28;
        c.text("Import", x, y, accent(), 1);
        y += 13;
        List<String> files = store.importable();
        if (files.isEmpty()) {
            c.text("Put an exported .json file in the import folder.", x, y, Theme.MUTED, 1);
            y += 13;
        }
        for (String name : files) {
            button("Import " + name, x, y, Math.min(w, 220), 18, false, () -> {
                if (store.importProfile(name)) {
                    host.apply();
                    notify("Imported", store.settings().profile);
                } else {
                    notify("That did not work", "That is not a valid profile.");
                }
            });
            y += 21;
        }
        button("Open import folder", x, y, 120, 18, false, () -> host.openFolder(store.root().resolve("import")));
        return y + 20;
    }

    // ---- HUD editor ----

    private void hudEditor() {
        int w = c.width();
        int h = c.height();
        c.rect(0, 0, w, h, host.inWorld() ? 0x60000000 : 0xFF150F22);
        GameData sample = GameData.SAMPLE;
        for (Module module : Modules.ALL) {
            if (!module.hud() || !store.enabled(module.id()) || locked(module)) continue;
            Hud.Box box = Hud.draw(c, store, module, sample);
            boolean over = hover(box.x(), box.y(), box.w(), box.h());
            int color = over ? accent() : 0x80FFFFFF;
            c.rect(box.x() - 1, box.y() - 1, box.w() + 2, 1, color);
            c.rect(box.x() - 1, box.y() + box.h(), box.w() + 2, 1, color);
            c.rect(box.x() - 1, box.y(), 1, box.h(), color);
            c.rect(box.x() + box.w(), box.y(), 1, box.h(), color);
            double[] grab = new double[2];
            hit(box.x(), box.y(), box.w(), box.h(), (px, py) -> {
                grab[0] = px - box.x();
                grab[1] = py - box.y();
            }, (px, py) -> {
                Store.ModState state = store.state(module);
                state.x = (float) Math.clamp((px - grab[0]) / Math.max(1, w - box.w()), 0, 1);
                state.y = (float) Math.clamp((py - grab[1]) / Math.max(1, h - box.h()), 0, 1);
            });
        }
        int bx = w / 2 - 110;
        int by = h / 2 - 30;
        Draw.card(c, bx, by, 220, 60, 8, Theme.PANEL, Theme.BORDER);
        Draw.centered(c, "Drag the parts into place", w / 2, by + 9, Theme.TEXT, 1);
        button("Reset positions", bx + 10, by + 30, 120, 20, false, () -> {
            for (Module module : Modules.ALL) {
                if (!module.hud()) continue;
                store.state(module).x = module.defaultX();
                store.state(module).y = module.defaultY();
            }
            store.saveProfile();
        });
        button("Done", bx + 138, by + 30, 72, 20, true, () -> go(Page.MODS));
    }
}
