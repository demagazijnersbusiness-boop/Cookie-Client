package nl.cookieclient.core;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/** Settings and mod profiles, stored in the installation's config folder. */
public final class Store {
    /** Settings shared by all profiles. */
    public static final class Settings {
        public String profile = "Default";
        public int theme = 0;
        public String customBackground = "";
        public int accent = 0;
        public int uiSize = 0; // -1 smaller, 0 auto, 1 larger
        public int cardColor = 0;
        public boolean waypoint;
        public double waypointX;
        public double waypointZ;
        public Set<String> favorites = new LinkedHashSet<>();
    }

    public static final class ModState {
        public boolean enabled;
        public float x;
        public float y;
        public Map<String, Double> options = new LinkedHashMap<>();
    }

    public static final class Profile {
        public Map<String, ModState> mods = new LinkedHashMap<>();
    }

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    private static final Pattern NAME = Pattern.compile("[\\p{L}\\p{N} _-]{1,24}");
    private static final long MAX_FILE = 256 * 1024;

    private final Path root;
    private Settings settings;
    private Profile profile;
    private String warning;

    public Store(Path root) {
        this.root = root;
        settings = read(root.resolve("settings.json"), Settings.class);
        if (settings == null) settings = new Settings();
        if (settings.favorites == null) settings.favorites = new LinkedHashSet<>();
        if (!validName(settings.profile)) settings.profile = "Default";
        profile = load(settings.profile);
    }

    public Path root() {
        return root;
    }

    public Settings settings() {
        return settings;
    }

    /** A problem to show once, or null. */
    public String takeWarning() {
        String out = warning;
        warning = null;
        return out;
    }

    public static boolean validName(String name) {
        return name != null && NAME.matcher(name).matches() && !name.isBlank() && name.equals(name.strip());
    }

    // ---- module state ----

    public ModState state(Module module) {
        ModState state = profile.mods.get(module.id());
        if (state == null) {
            state = defaults(module);
            profile.mods.put(module.id(), state);
        }
        return state;
    }

    private static ModState defaults(Module module) {
        ModState state = new ModState();
        state.enabled = module.enabledByDefault();
        state.x = module.defaultX();
        state.y = module.defaultY();
        return state;
    }

    public boolean enabled(String id) {
        Module module = Modules.byId(id);
        return module != null && state(module).enabled;
    }

    public void setEnabled(Module module, boolean enabled) {
        state(module).enabled = enabled;
        saveProfile();
    }

    public double option(String id, String key) {
        Module module = Modules.byId(id);
        if (module == null) return 0;
        for (Module.Option option : module.options()) {
            if (option.key().equals(key)) {
                Double value = state(module).options.get(key);
                return value == null ? option.def() : option.clamp(value);
            }
        }
        return 0;
    }

    public void setOption(Module module, Module.Option option, double value) {
        state(module).options.put(option.key(), option.clamp(value));
        saveProfile();
    }

    public void reset(Module module) {
        profile.mods.put(module.id(), defaults(module));
        saveProfile();
    }

    public void resetAll() {
        profile = new Profile();
        saveProfile();
    }

    public void toggleFavorite(String id) {
        if (!settings.favorites.remove(id)) settings.favorites.add(id);
        saveSettings();
    }

    // ---- profiles ----

    private Path profileFile(String name) {
        return root.resolve("profiles").resolve(name + ".json");
    }

    public List<String> profiles() {
        List<String> names = jsonNames(root.resolve("profiles"));
        if (!names.contains(settings.profile)) names.add(settings.profile);
        names.sort(String.CASE_INSENSITIVE_ORDER);
        return names;
    }

    private boolean taken(String name) {
        return profiles().stream().anyMatch(name::equalsIgnoreCase);
    }

    /** Creates a copy of the current profile under a new name and switches to it. */
    public boolean create(String name) {
        if (!validName(name) || taken(name)) return false;
        saveProfile();
        profile = GSON.fromJson(GSON.toJson(profile), Profile.class);
        settings.profile = name;
        saveProfile();
        saveSettings();
        return true;
    }

    public boolean switchTo(String name) {
        if (!profiles().contains(name)) return false;
        saveProfile();
        settings.profile = name;
        profile = load(name);
        saveSettings();
        return true;
    }

    public boolean rename(String name) {
        if (!validName(name) || taken(name)) return false;
        String old = settings.profile;
        settings.profile = name;
        saveProfile();
        try {
            Files.deleteIfExists(profileFile(old));
        } catch (IOException e) {
            warning = "The old profile file could not be removed.";
        }
        saveSettings();
        return true;
    }

    /** Deletes the active profile. The last one cannot be deleted. */
    public boolean delete() {
        List<String> names = profiles();
        if (names.size() < 2) return false;
        String old = settings.profile;
        names.remove(old);
        settings.profile = names.getFirst();
        profile = load(settings.profile);
        try {
            Files.deleteIfExists(profileFile(old));
        } catch (IOException e) {
            warning = "The profile could not be removed.";
        }
        saveSettings();
        return true;
    }

    /** Writes the active profile to export/. Returns the file, or null. */
    public Path export() {
        Path file = root.resolve("export").resolve(settings.profile + ".json");
        return write(file, profile) ? file : null;
    }

    /** Names of files waiting in import/. */
    public List<String> importable() {
        return jsonNames(root.resolve("import"));
    }

    public boolean importProfile(String name) {
        if (!validName(name)) return false;
        Profile read = read(root.resolve("import").resolve(name + ".json"), Profile.class);
        if (read == null || read.mods == null || read.mods.isEmpty()) return false;
        String target = name;
        for (int i = 2; taken(target); i++) target = name + " " + i;
        if (!validName(target)) return false;
        saveProfile();
        profile = clean(read);
        settings.profile = target;
        saveProfile();
        saveSettings();
        return true;
    }

    /** Drops unknown mods and clamps values from a file someone else may have written. */
    private static Profile clean(Profile in) {
        Profile out = new Profile();
        if (in == null || in.mods == null) return out;
        in.mods.forEach((id, state) -> {
            Module module = Modules.byId(id);
            if (module == null || state == null) return;
            ModState safe = defaults(module);
            safe.enabled = state.enabled;
            safe.x = Float.isFinite(state.x) ? Math.clamp(state.x, 0f, 1f) : safe.x;
            safe.y = Float.isFinite(state.y) ? Math.clamp(state.y, 0f, 1f) : safe.y;
            for (Module.Option option : module.options()) {
                Double value = state.options == null ? null : state.options.get(option.key());
                if (value != null) safe.options.put(option.key(), option.clamp(value));
            }
            out.mods.put(id, safe);
        });
        return out;
    }

    // ---- files ----

    private Profile load(String name) {
        return clean(read(profileFile(name), Profile.class));
    }

    public void saveProfile() {
        write(profileFile(settings.profile), profile);
    }

    public void saveSettings() {
        write(root.resolve("settings.json"), settings);
    }

    private static List<String> jsonNames(Path dir) {
        var names = new ArrayList<String>();
        try (var files = Files.list(dir)) {
            files.map(f -> f.getFileName().toString())
                    .filter(f -> f.endsWith(".json"))
                    .map(f -> f.substring(0, f.length() - 5))
                    .filter(Store::validName)
                    .sorted()
                    .forEach(names::add);
        } catch (IOException ignored) {
            // The folder does not exist yet.
        }
        return names;
    }

    private <T> T read(Path file, Class<T> type) {
        if (!Files.isRegularFile(file)) return null;
        try {
            if (Files.size(file) > MAX_FILE) throw new IOException("too large");
            return GSON.fromJson(Files.readString(file, StandardCharsets.UTF_8), type);
        } catch (IOException | RuntimeException e) {
            warning = "Could not read " + file.getFileName() + "; a copy was kept as .broken";
            try {
                Files.copy(file, file.resolveSibling(file.getFileName() + ".broken"),
                        StandardCopyOption.REPLACE_EXISTING);
            } catch (IOException ignored) {
                // Keeping a copy is best effort.
            }
            return null;
        }
    }

    private boolean write(Path file, Object value) {
        try {
            Files.createDirectories(file.getParent());
            Path part = file.resolveSibling(file.getFileName() + ".tmp");
            Files.writeString(part, GSON.toJson(value), StandardCharsets.UTF_8);
            Files.move(part, file, StandardCopyOption.REPLACE_EXISTING);
            return true;
        } catch (IOException e) {
            warning = "Saving failed: " + file.getFileName();
            return false;
        }
    }
}
