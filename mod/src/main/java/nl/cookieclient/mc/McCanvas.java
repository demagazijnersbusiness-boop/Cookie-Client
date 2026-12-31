package nl.cookieclient.mc;

import com.mojang.blaze3d.platform.NativeImage;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.HashMap;
import java.util.Map;
import javax.imageio.ImageIO;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.renderer.texture.ExternalTextureProvider;
import net.minecraft.client.renderer.texture.TextureResources;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.ItemStack;
import nl.cookieclient.core.Canvas;
import nl.cookieclient.core.Pictures;

/**
 * Draws in "Cookie units": a whole number of screen pixels each, independent of
 * Minecraft's GUI scale, so corners, text and skins stay sharp.
 */
final class McCanvas implements Canvas {
    private record Texture(Identifier id, int width, int height, boolean ready) {}

    private static final Map<String, Texture> TEXTURES = new HashMap<>();

    private final GuiGraphicsExtractor graphics;
    private final Minecraft minecraft = Minecraft.getInstance();
    private final int unit;

    private McCanvas(GuiGraphicsExtractor graphics, int unit) {
        this.graphics = graphics;
        this.unit = unit;
    }

    /** Screen pixels per Cookie unit. */
    static int unit(int uiSize) {
        var window = Minecraft.getInstance().getWindow();
        int width = window.getWidth();
        int height = window.getHeight();
        int unit = height >= 1300 ? 3 : height >= 700 ? 2 : 1;
        int most = Math.max(1, Math.min(width / 640, height / 360));
        return Math.clamp(unit + uiSize, 1, most);
    }

    /** Cookie units per Minecraft GUI unit is the inverse of this factor. */
    static float factor(int unit) {
        return (float) (unit / (double) Minecraft.getInstance().getWindow().getGuiScale());
    }

    /** Call {@link #end()} when done. */
    static McCanvas begin(GuiGraphicsExtractor graphics, int uiSize) {
        int unit = unit(uiSize);
        graphics.pose().pushMatrix();
        graphics.pose().scale(factor(unit), factor(unit));
        return new McCanvas(graphics, unit);
    }

    void end() {
        graphics.pose().popMatrix();
    }

    @Override
    public int width() {
        return minecraft.getWindow().getWidth() / unit;
    }

    @Override
    public int height() {
        return minecraft.getWindow().getHeight() / unit;
    }

    @Override
    public void rect(int x, int y, int w, int h, int argb) {
        if (w > 0 && h > 0) graphics.fill(x, y, x + w, y + h, argb);
    }

    @Override
    public void text(String text, int x, int y, int argb, int scale) {
        graphics.pose().pushMatrix();
        graphics.pose().translate(x, y);
        graphics.pose().scale(scale, scale);
        graphics.text(minecraft.font, text, 0, 0, argb, false);
        graphics.pose().popMatrix();
    }

    @Override
    public int textWidth(String text, int scale) {
        return minecraft.font.width(text) * scale;
    }

    /** The picture is resized to the exact screen size first, so it is neither blurry nor jagged. */
    @Override
    public void image(String id, BufferedImage picture, int x, int y, int w, int h) {
        int pw = Math.clamp(w * unit, 1, 4096);
        int ph = Math.clamp(h * unit, 1, 4096);
        String key = id + "@" + w + "x" + h;
        Texture texture = TEXTURES.get(key);
        if (texture == null || texture.width != pw || texture.height != ph) {
            if (TEXTURES.size() > 12) {
                TEXTURES.values().forEach(t -> minecraft.getTextureManager().release(t.id));
                TEXTURES.clear();
            }
            texture = upload(key, picture, pw, ph);
            TEXTURES.put(key, texture);
        }
        if (texture.ready) {
            graphics.blit(GuiPipeline.TEXTURED, texture.id, x, y, 0f, 0f, w, h, pw, ph, pw, ph);
        }
    }

    private Texture upload(String key, BufferedImage picture, int w, int h) {
        Identifier id = Identifier.fromNamespaceAndPath("cookieclient",
                "ui/" + Integer.toHexString(key.hashCode()));
        try {
            BufferedImage sized = Pictures.resize(picture, w, h);
            var bytes = new ByteArrayOutputStream();
            ImageIO.write(sized, "png", bytes);
            // The pixels go to the graphics card right away; the texture manager
            // closes the texture again on release or when the id is reused.
            try (NativeImage image = NativeImage.read(new ByteArrayInputStream(bytes.toByteArray()))) {
                var resources = TextureResources.from2dImage(id::toString, image);
                minecraft.getTextureManager().registerProvider(id, new ExternalTextureProvider(resources));
            }
            return new Texture(id, w, h, true);
        } catch (IOException | RuntimeException e) {
            CookieClientMod.LOG.warn("Could not load picture {}", key, e);
            return new Texture(id, w, h, false);
        }
    }

    @Override
    public void pushClip(int x, int y, int w, int h) {
        graphics.enableScissor(x, y, x + w, y + h);
    }

    @Override
    public void popClip() {
        graphics.disableScissor();
    }

    @Override
    public void item(Object stack, int x, int y) {
        if (stack instanceof ItemStack item) graphics.fakeItem(item, x, y);
    }
}
