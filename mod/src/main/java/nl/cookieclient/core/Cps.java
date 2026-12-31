package nl.cookieclient.core;

import java.util.ArrayDeque;

/** Counts real presses in the last second. It never creates clicks. */
public final class Cps {
    private final ArrayDeque<Long> times = new ArrayDeque<>();
    private boolean down;

    public int update(boolean pressed, long now) {
        if (pressed && !down) times.add(now);
        down = pressed;
        while (!times.isEmpty() && now - times.peekFirst() > 1000) times.removeFirst();
        return times.size();
    }
}
