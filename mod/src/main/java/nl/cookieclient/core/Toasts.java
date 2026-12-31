package nl.cookieclient.core;

import java.util.ArrayList;
import java.util.List;

/** Short notifications in the top right corner. */
public final class Toasts {
    private record Toast(String title, String text, long since) {}

    private static final long LIFE = 3500;
    private final List<Toast> items = new ArrayList<>();

    public void add(String title, String text, long now) {
        items.add(new Toast(title, text, now));
        if (items.size() > 4) items.removeFirst();
    }

    public void draw(Canvas c, int accent, boolean animate, long now) {
        items.removeIf(t -> now - t.since > LIFE);
        int y = 8;
        for (Toast toast : items) {
            long age = now - toast.since;
            float in = animate ? Math.clamp(Math.min(age, LIFE - age) / 200f, 0f, 1f) : 1f;
            int w = Math.min(220, Math.max(c.textWidth(toast.title, 1), c.textWidth(toast.text, 1)) + 24);
            int x = c.width() - Math.round((w + 8) * in);
            Draw.card(c, x, y, w, 30, 5, Theme.PANEL, Theme.BORDER);
            c.rect(x + 6, y + 7, 2, 16, accent);
            c.text(Draw.fit(c, toast.title, w - 20, 1), x + 13, y + 6, accent, 1);
            c.text(Draw.fit(c, toast.text, w - 20, 1), x + 13, y + 17, Theme.TEXT, 1);
            y += 34;
        }
    }
}
