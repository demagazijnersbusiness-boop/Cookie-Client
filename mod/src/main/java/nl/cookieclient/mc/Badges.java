package nl.cookieclient.mc;

import java.util.UUID;
import net.minecraft.network.chat.Component;
import nl.cookieclient.core.Cookie;

/** Puts the Cookie or Crystal+ logo in front of names of Crystal Client players. */
public final class Badges {
    static volatile Cookie cookie;
    static volatile UUID self;

    private Badges() {}

    public static Component prefix(Component name, UUID id) {
        Cookie service = cookie;
        if (service == null || name == null || id == null) return name;
        String badge = service.badge(id);
        if (id.equals(self)) badge = service.plus() ? "plus" : "cookie";
        if (badge == null) return name;
        String glyph = badge.equals("plus") ? "\uE0C1 " : "\uE0C0 ";
        return Component.empty().append(Component.literal(glyph).withColor(0xFFFFFF)).append(name);
    }
}
