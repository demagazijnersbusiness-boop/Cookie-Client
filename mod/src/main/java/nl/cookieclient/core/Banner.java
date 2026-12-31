package nl.cookieclient.core;

/** A staff announcement, big and at the top of the screen. */
public final class Banner {
    private Banner() {}

    public static void draw(Canvas c, Cookie service, Toasts toasts, int accent, long now) {
        for (String gift = service.nextMessage(); gift != null; gift = service.nextMessage()) {
            toasts.add("Crystal Client", gift, now);
        }
        Cookie.Announcement a = service.banner(now);
        if (a == null) return;
        int most = Math.max(160, Math.min(360, c.width() - 24));
        int scale = c.textWidth(a.text(), 2) <= most - 24 ? 2 : 1;
        var lines = scale == 2 ? java.util.List.of(a.text()) : Draw.wrap(c, a.text(), most - 24, 4);
        String head = a.role().toUpperCase(java.util.Locale.ROOT) + "  " + a.by();
        int width = c.textWidth(head, 1);
        for (String line : lines) width = Math.max(width, c.textWidth(line, scale));
        int w = Math.min(most, width + 24);
        int h = 22 + lines.size() * (scale == 2 ? 20 : 11) + 4;
        int x = (c.width() - w) / 2;
        int y = 30;
        Draw.card(c, x, y, w, h, 6, 0xF0140E22, accent);
        Draw.centered(c, head, c.width() / 2, y + 7, Theme.GOLD, 1);
        int ly = y + 21;
        for (String line : lines) {
            Draw.centered(c, line, c.width() / 2, ly, Theme.TEXT, scale);
            ly += scale == 2 ? 20 : 11;
        }
    }
}
