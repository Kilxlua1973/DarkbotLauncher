package eu.darkbot.mod.link;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;

/**
 * The line to the launcher that started the game. It only exists on this computer, and only for this one start: the launcher
 * gives the game a port and a key that works once. Over it come the accounts, never a password; nothing of it is written down.
 * And the player's own capes, which only they see.
 */
public final class Launcher {
    /** „<port>:<key>“ */
    public static final String VARIABLE = "DARKBOT_LINK";

    /** Without the launcher: nothing to choose from. */
    public static final Launcher NONE = new Launcher(line -> {});

    private static final int MOST = 64 * 1024;
    private static final int PATIENCE = 40;

    public record Account(String id, String name, String uuid, boolean active) {}

    public record Session(String name, String uuid, String token, String xuid, String clientId) {
        @Override
        public String toString() {
            // The token must not end up in a log.
            return "Session[" + name + "]";
        }
    }

    /** One of the player's own capes; `file` is a picture on this computer. */
    public record Cape(String id, String name, String file) {}

    /** What the launcher answered instead: a code for {@link eu.darkbot.mod.Texts} and its own words. */
    public static final class Refused extends RuntimeException {
        public final String code;

        Refused(String code, String text) {
            super(text, null, false, false);
            this.code = code;
        }
    }

    private final Consumer<String> log;
    private final Map<Integer, CompletableFuture<JsonObject>> open = new ConcurrentHashMap<>();
    private final AtomicInteger next = new AtomicInteger(1);
    private volatile OutputStream out;
    private volatile List<Account> accounts = List.of();
    private volatile Cape cape;

    private Launcher(Consumer<String> log) {
        this.log = log;
    }

    public static Launcher connect(Map<String, String> env, String version, Consumer<String> log) {
        String given = env.get(VARIABLE);
        if (given == null || !given.matches("\\d{1,5}:[A-Za-z0-9_-]{16,200}")) return NONE;
        int cut = given.indexOf(':');
        int port = Integer.parseInt(given.substring(0, cut));
        if (port < 1 || port > 65535) return NONE;
        Launcher launcher = new Launcher(log);
        Thread reader = new Thread(() -> launcher.run(port, given.substring(cut + 1), version), "DarkBot launcher link");
        reader.setDaemon(true);
        reader.start();
        return launcher;
    }

    private void run(int port, String key, String version) {
        try (Socket socket = new Socket()) {
            socket.connect(new InetSocketAddress(InetAddress.getLoopbackAddress(), port), 5000);
            socket.setTcpNoDelay(true);
            out = socket.getOutputStream();
            JsonObject hello = new JsonObject();
            hello.addProperty("key", key);
            hello.addProperty("version", version);
            ask("hello", hello).thenAccept(this::keep).exceptionally(e -> null);
            BufferedReader in = new BufferedReader(new InputStreamReader(socket.getInputStream(), StandardCharsets.UTF_8));
            for (String line = in.readLine(); line != null; line = in.readLine()) read(line);
        } catch (IOException e) {
            log.accept("[DarkBot] No line to the launcher: " + e.getClass().getSimpleName());
        } finally {
            // The cape stays on: the game goes on without the launcher.
            out = null;
            accounts = List.of();
            open.values().forEach(f -> f.completeExceptionally(new Refused("GONE", "")));
            open.clear();
        }
    }

    private void read(String line) {
        try {
            JsonObject o = JsonParser.parseString(line).getAsJsonObject();
            if (o.has("tell")) {
                // Not asked for: somebody changed it in the launcher.
                if (o.get("tell").getAsString().equals("cape")) cape = cape(o.get("cape"));
                return;
            }
            CompletableFuture<JsonObject> f = open.remove(o.get("id").getAsInt());
            if (f == null) return;
            if (o.get("ok") instanceof JsonObject ok) {
                f.complete(ok);
            } else {
                JsonObject error = o.getAsJsonObject("error");
                f.completeExceptionally(new Refused(error.get("code").getAsString(), error.get("text").getAsString()));
            }
        } catch (RuntimeException broken) {
            log.accept("[DarkBot] The launcher said something unknown.");
        }
    }

    private CompletableFuture<JsonObject> ask(String what, JsonObject more) {
        OutputStream to = out;
        if (to == null) return CompletableFuture.failedFuture(new Refused("GONE", ""));
        int id = next.getAndIncrement();
        more.addProperty("id", id);
        more.addProperty("ask", what);
        CompletableFuture<JsonObject> answer = new CompletableFuture<>();
        open.put(id, answer);
        byte[] line = (more + "\n").getBytes(StandardCharsets.UTF_8);
        try {
            if (line.length > MOST) throw new IOException("too long");
            synchronized (this) {
                to.write(line);
                to.flush();
            }
        } catch (IOException e) {
            open.remove(id);
            return CompletableFuture.failedFuture(new Refused("GONE", ""));
        }
        // Microsoft may take its time when the sign-in is renewed.
        return answer.orTimeout(PATIENCE, TimeUnit.SECONDS).whenComplete((ok, e) -> open.remove(id));
    }

    private List<Account> keep(JsonObject answer) {
        List<Account> found = new ArrayList<>();
        if (answer.get("accounts") instanceof JsonArray list) {
            for (JsonElement e : list) {
                JsonObject a = e.getAsJsonObject();
                found.add(new Account(a.get("id").getAsString(), a.get("name").getAsString(), a.get("uuid").getAsString(), a.get("active").getAsBoolean()));
            }
        }
        accounts = List.copyOf(found);
        if (answer.has("cape")) cape = cape(answer.get("cape"));
        return accounts;
    }

    private static Cape cape(JsonElement e) {
        if (!(e instanceof JsonObject o)) return null;
        return new Cape(o.get("id").getAsString(), o.get("name").getAsString(), o.get("file").getAsString());
    }

    /** The launcher is on the other end. */
    public boolean there() {
        return out != null;
    }

    /** As the launcher said last. */
    public List<Account> accounts() {
        return accounts;
    }

    public CompletableFuture<List<Account>> refresh() {
        return ask("accounts", new JsonObject()).thenApply(this::keep);
    }

    /** Everything needed to play as this account. */
    public CompletableFuture<Session> session(String account) {
        JsonObject more = new JsonObject();
        more.addProperty("account", account);
        return ask("session", more).thenApply(o -> new Session(
            o.get("name").getAsString(),
            o.get("uuid").getAsString(),
            o.get("token").getAsString(),
            o.has("xuid") ? o.get("xuid").getAsString() : "",
            o.has("clientId") ? o.get("clientId").getAsString() : ""));
    }

    /** Brings the launcher to the front, where another account can be added. */
    public CompletableFuture<Void> showLogin() {
        return ask("login", new JsonObject()).thenAccept(o -> {});
    }

    /** The own cape that is on; null: none. */
    public Cape cape() {
        return cape;
    }

    /** All own capes, as they are in the launcher right now. */
    public CompletableFuture<List<Cape>> capes() {
        return ask("capes", new JsonObject()).thenApply(o -> {
            List<Cape> found = new ArrayList<>();
            if (o.get("capes") instanceof JsonArray list) {
                for (JsonElement e : list) found.add(cape(e));
            }
            return List.copyOf(found);
        });
    }

    /** Puts an own cape on; null: takes it off. The launcher tells it to every game that is running. */
    public CompletableFuture<Void> wear(String id) {
        JsonObject more = new JsonObject();
        more.addProperty("cape", id == null ? "" : id);
        return ask("cape", more).thenAccept(o -> {});
    }

    /** Brings the launcher to the front, where capes are made. */
    public CompletableFuture<Void> showCapes() {
        return ask("capepage", new JsonObject()).thenAccept(o -> {});
    }
}
