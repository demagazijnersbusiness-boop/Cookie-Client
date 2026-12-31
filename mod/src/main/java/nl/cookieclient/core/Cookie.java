package nl.cookieclient.core;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

/**
 * The Crystal server: cookies, Crystal+, the pass, codes, friends and badges. The
 * launcher writes the address and a login token to service.json; the mod never
 * sends the Minecraft token anywhere. All requests run off the game thread.
 */
public final class Cookie {
    public record Friend(String name, boolean online, String server, String state, boolean plus) {}

    public record Announcement(long id, String by, String role, String text) {}

    private volatile Announcement announcement;
    private long shownId;
    private long shownSince;
    private final java.util.Set<Long> gifts = ConcurrentHashMap.newKeySet();
    private final java.util.Queue<String> messages = new java.util.concurrent.ConcurrentLinkedQueue<>();

    private final ExecutorService worker = Executors.newSingleThreadExecutor(task -> {
        Thread thread = new Thread(task, "cookie-service");
        thread.setDaemon(true);
        return thread;
    });
    private final Map<UUID, String> badges = new ConcurrentHashMap<>();
    private String url = "";
    private String token = "";
    private HttpClient http;
    private volatile JsonObject me;
    private volatile List<Friend> friends = List.of();
    private volatile String problem = "Start the game from the Crystal Client launcher.";

    public Cookie() {}

    public Cookie(Path config) {
        try {
            Path file = config.resolve("service.json");
            if (!Files.isRegularFile(file) || Files.size(file) > 4096) return;
            JsonObject info = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
            String address = info.get("url").getAsString().replaceAll("/+$", "");
            if (!allowed(address)) return;
            url = address;
            token = info.get("token").getAsString();
            problem = "Connecting...";
        } catch (IOException | RuntimeException e) {
            problem = "service.json could not be read.";
        }
    }

    /** HTTPS everywhere; plain HTTP only for a server on this PC. */
    public static boolean allowed(String address) {
        return address.startsWith("https://")
                || address.matches("http://(127\\.0\\.0\\.1|localhost)(:\\d{1,5})?");
    }

    public boolean connected() {
        return me != null;
    }

    public String problem() {
        return problem;
    }

    /** "owner", "mod" or empty. */
    public String role() {
        JsonObject m = me;
        return m != null && m.has("role") ? m.get("role").getAsString() : "";
    }

    public boolean plus() {
        JsonObject m = me;
        return m != null && m.has("plus") && m.get("plus").getAsBoolean();
    }

    public int number(String key) {
        JsonObject m = me;
        return m != null && m.has(key) ? m.get(key).getAsInt() : 0;
    }

    public int pass(String key) {
        JsonObject m = me;
        return m != null && m.has("pass") ? m.getAsJsonObject("pass").get(key).getAsInt() : 0;
    }

    public boolean passOpen() {
        JsonObject m = me;
        return m != null && m.has("pass") && m.getAsJsonObject("pass").get("open").getAsBoolean();
    }

    /** Accent 0 is free; the others come from the event pass. */
    public boolean owns(String accent) {
        JsonObject m = me;
        if (accent.equals("Crystal")) return true;
        if (m == null || !m.has("accents")) return false;
        for (JsonElement owned : m.getAsJsonArray("accents")) {
            if (owned.getAsString().equals(accent)) return true;
        }
        return false;
    }

    public String badge(UUID id) {
        return badges.get(id);
    }

    public List<Friend> friends() {
        return friends;
    }

    private JsonObject request(String path, JsonObject body) throws IOException {
        if (http == null) http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(5)).build();
        var builder = HttpRequest.newBuilder(URI.create(url + path))
                .timeout(Duration.ofSeconds(10))
                .header("Authorization", "Bearer " + token)
                .header("Content-Type", "application/json");
        if (body != null) builder.POST(HttpRequest.BodyPublishers.ofString(body.toString()));
        try {
            var reply = http.send(builder.build(), HttpResponse.BodyHandlers.ofString());
            JsonObject json = JsonParser.parseString(reply.body()).getAsJsonObject();
            if (reply.statusCode() != 200) {
                throw new IOException(json.has("error") ? json.get("error").getAsString() : "Server error");
            }
            return json;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException("Interrupted");
        } catch (RuntimeException e) {
            throw new IOException("Bad reply from the Crystal server");
        }
    }

    private void send(String path, JsonObject body, Consumer<JsonObject> use, Consumer<String> result) {
        if (token.isEmpty()) {
            if (result != null) result.accept(problem);
            return;
        }
        worker.execute(() -> {
            try {
                use.accept(request(path, body));
                if (result != null) result.accept(null);
            } catch (IOException e) {
                String text = e instanceof java.net.ConnectException || e.getMessage() == null
                        ? "The Crystal server cannot be reached." : e.getMessage();
                if (me == null) problem = text;
                if (result != null) result.accept(text);
            }
        });
    }

    /** Counts playing time and reports the server for friends. Call once a minute. */
    public void beat(boolean playing, String server) {
        JsonObject body = new JsonObject();
        body.addProperty("playing", playing);
        body.addProperty("server", server);
        send("/v1/heartbeat", body, json -> me = json, null);
    }

    /** Asks which of these players use Crystal Client right now. */
    public void lookup(Collection<UUID> players) {
        JsonObject body = new JsonObject();
        var list = new com.google.gson.JsonArray();
        players.stream().limit(200).forEach(id -> list.add(id.toString().replace("-", "")));
        body.add("uuids", list);
        var asked = List.copyOf(players);
        send("/v1/badges", body, json -> {
            JsonObject found = json.getAsJsonObject("badges");
            for (UUID id : asked) {
                JsonElement badge = found.get(id.toString().replace("-", ""));
                if (badge == null) badges.remove(id);
                else badges.put(id, badge.getAsString());
            }
        }, null);
    }

    /** Fetches the running announcement and new gifts. */
    public void news() {
        send("/v1/news", null, json -> {
            JsonElement a = json.get("announcement");
            if (a == null || a.isJsonNull()) {
                announcement = null;
            } else {
                JsonObject o = a.getAsJsonObject();
                announcement = new Announcement(o.get("id").getAsLong(), o.get("by").getAsString(),
                        o.get("role").getAsString(), o.get("text").getAsString());
            }
            for (JsonElement element : json.getAsJsonArray("gifts")) {
                JsonObject g = element.getAsJsonObject();
                if (!gifts.add(g.get("id").getAsLong())) continue;
                int crystals = g.get("crystals").getAsInt();
                int days = g.get("plus_days").getAsInt();
                String got = crystals > 0 ? crystals + " crystals" : "";
                if (days > 0) got += (got.isEmpty() ? "" : " and ") + days + " days of Crystal+";
                messages.add(g.get("by").getAsString() + " gave you " + got + "!");
            }
        }, null);
    }

    /** A gift message that has not been shown yet, or null. */
    public String nextMessage() {
        return messages.poll();
    }

    /** The announcement to show now: each one stays on screen for 15 seconds. */
    public Announcement banner(long now) {
        Announcement a = announcement;
        if (a == null) return null;
        if (a.id() != shownId) {
            shownId = a.id();
            shownSince = now;
        }
        return now - shownSince < 15_000 ? a : null;
    }

    public void redeem(String code, Consumer<String> result) {
        JsonObject body = new JsonObject();
        body.addProperty("code", code);
        send("/v1/redeem", body, json -> me = json, result);
    }

    public void buyPlus(Consumer<String> result) {
        send("/v1/plus", new JsonObject(), json -> me = json, result);
    }

    public void refreshFriends() {
        send("/v1/friends", null, json -> {
            var list = new ArrayList<Friend>();
            for (JsonElement element : json.getAsJsonArray("friends")) {
                JsonObject f = element.getAsJsonObject();
                list.add(new Friend(f.get("name").getAsString(), f.get("online").getAsBoolean(),
                        f.get("server").getAsString(), f.get("state").getAsString(),
                        f.get("plus").getAsBoolean()));
            }
            friends = List.copyOf(list);
        }, null);
    }
}
