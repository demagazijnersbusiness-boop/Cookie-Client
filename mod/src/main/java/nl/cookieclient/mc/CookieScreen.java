package nl.cookieclient.mc;

import com.mojang.blaze3d.platform.InputConstants;
import java.lang.reflect.Method;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import nl.cookieclient.core.Key;
import nl.cookieclient.core.Menu;

/** Shows the Crystal menus as a Minecraft screen and passes input on. */
final class CookieScreen extends Screen {
    private final CookieClientMod mod;
    final Menu menu;
    /** Never drawn: focusing it switches the game's text input on. */
    private EditBox textInput;

    CookieScreen(CookieClientMod mod, Menu.Page page) {
        super(Component.literal("Crystal Client"));
        this.mod = mod;
        mod.host.readOptions();
        this.menu = new Menu(mod.store, mod.host, mod.toasts, mod.backgrounds, page);
    }

    /**
     * The same turning panorama as the normal title screen, without the blur that other
     * screens get. The method is looked up by name, so a change in its parameters
     * cannot break the build; then the game's normal (blurred) background is used.
     */
    @Override
    public void extractBackground(GuiGraphicsExtractor graphics) {
        if (minecraft.level != null) return;
        if (!panorama(graphics)) super.extractBackground(graphics);
    }

    private boolean panorama(GuiGraphicsExtractor graphics) {
        for (Method method : Screen.class.getDeclaredMethods()) {
            if (!method.getName().equals("extractPanorama")) continue;
            Class<?>[] types = method.getParameterTypes();
            Object[] args = new Object[types.length];
            for (int i = 0; i < types.length; i++) {
                if (types[i] == GuiGraphicsExtractor.class) args[i] = graphics;
                else if (types[i] == float.class) args[i] = 1.0f;
                else if (types[i] == boolean.class) args[i] = true;
                else return false;
            }
            try {
                method.setAccessible(true);
                method.invoke(this, args);
                return true;
            } catch (ReflectiveOperationException | RuntimeException e) {
                CookieClientMod.LOG.warn("Could not draw the panorama", e);
                return false;
            }
        }
        return false;
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor graphics) {
        if (textInput == null) textInput = new EditBox(font, 0, 0, 10, 10, Component.empty());
        if (textInput.isFocused() != menu.typing()) textInput.setFocused(menu.typing());

        McCanvas canvas = McCanvas.begin(graphics, mod.store.settings().uiSize);
        float factor = McCanvas.factor(McCanvas.unit(mod.store.settings().uiSize));
        menu.draw(canvas, graphics.mouseX() / factor, graphics.mouseY() / factor,
                System.currentTimeMillis(), mod.gameData());
        canvas.end();
    }

    private double units(double gui) {
        return gui / McCanvas.factor(McCanvas.unit(mod.store.settings().uiSize));
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        if (event.button() == InputConstants.MOUSE_BUTTON_LEFT) {
            menu.press(units(event.x()), units(event.y()));
        }
        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        menu.release();
        return true;
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        menu.drag(units(event.x()), units(event.y()));
        return true;
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double horizontal, double vertical) {
        menu.scroll(vertical);
        return true;
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        int code = event.key();
        Key key = code == InputConstants.KEY_ESCAPE ? Key.ESCAPE
                : code == InputConstants.KEY_RETURN || code == InputConstants.KEY_NUMPADENTER ? Key.ENTER
                : code == InputConstants.KEY_BACKSPACE ? Key.BACKSPACE
                : mod.isMenuKey(code) ? Key.MENU
                : Key.OTHER;
        menu.key(key, code);
        return true;
    }

    @Override
    public boolean charTyped(CharacterEvent event) {
        menu.type(event.codepointAsString());
        return true;
    }

    @Override
    public void removed() {
        if (textInput != null) textInput.setFocused(false);
        menu.release();
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return false;
    }
}
