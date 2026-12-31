package nl.cookieclient.core;

import com.google.gson.Gson;
import com.google.gson.JsonObject;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import javax.imageio.ImageIO;

/**
 * The signed-in player. The launcher writes account.json, skin.png and cape.png after
 * it verified the account. No tokens are stored here.
 */
public record Account(String name, boolean verified, boolean slim, BufferedImage skin, BufferedImage cape) {

    public static Account load(Path dir, String sessionName) {
        try {
            Path info = dir.resolve("account.json");
            if (Files.isRegularFile(info) && Files.size(info) < 8192) {
                JsonObject json = new Gson().fromJson(Files.readString(info), JsonObject.class);
                // Only trust the files if they belong to the account that is playing.
                if (json != null && json.has("name") && json.get("name").getAsString().equals(sessionName)) {
                    boolean slim = json.has("slim") && json.get("slim").getAsBoolean();
                    BufferedImage skin = picture(dir.resolve("skin.png"));
                    if (skin != null && (skin.getWidth() != 64 || (skin.getHeight() != 64 && skin.getHeight() != 32))) {
                        skin = null;
                    }
                    return new Account(sessionName, true, slim, skin, picture(dir.resolve("cape.png")));
                }
            }
        } catch (IOException | RuntimeException ignored) {
            // Fall through: show the name without a skin.
        }
        return new Account(sessionName, false, false, null, null);
    }

    private static BufferedImage picture(Path file) {
        try {
            if (!Files.isRegularFile(file) || Files.size(file) > 1024 * 1024) return null;
            return ImageIO.read(file.toFile());
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }
}
