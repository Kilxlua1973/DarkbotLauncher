package eu.darkbot.mod;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** What is switched on and how it looks, in `config/darkbot/`. Several sets of it can be kept under a name. */
public final class Config {
    static final String FIRST = "Standard";
    static final int MOST = 30;

    private final Path file;
    /** All sets but the one in use hold what was saved; that one is in the features themselves. */
    private final Map<String, JsonObject> sets = new LinkedHashMap<>();
    private String active = FIRST;
    private boolean on = true;
    private boolean light;
    final Setting.Key menuKey = new Setting.Key("menu", Keys.RIGHT_SHIFT);

    Config(Path file) {
        this.file = file;
        JsonObject o = Files.read(file);
        if (o != null) {
            on = flag(o, "on", true);
            light = flag(o, "light", false);
            menuKey.load(o.get("menuKey"));
            if (o.get("sets") instanceof JsonObject all) {
                for (Map.Entry<String, JsonElement> e : all.entrySet()) {
                    if (e.getValue() instanceof JsonObject set && sets.size() < MOST && !clean(e.getKey()).isEmpty()) sets.put(clean(e.getKey()), set);
                }
            }
            JsonElement name = o.get("active");
            if (name != null && name.isJsonPrimitive() && sets.containsKey(name.getAsString())) active = name.getAsString();
            else if (!sets.isEmpty()) active = sets.keySet().iterator().next();
        }
        if (sets.isEmpty()) sets.put(FIRST, new JsonObject());
        fill(sets.get(active));
    }

    private static boolean flag(JsonObject o, String key, boolean standard) {
        JsonElement e = o.get(key);
        return e != null && e.isJsonPrimitive() && e.getAsJsonPrimitive().isBoolean() ? e.getAsBoolean() : standard;
    }

    static String clean(String name) {
        String s = name.replaceAll("[\\p{Cntrl}\\u00a7]", "").strip();
        return s.length() > 24 ? s.substring(0, 24).strip() : s;
    }

    private static void fill(JsonObject set) {
        for (Feature f : Features.all()) f.load(set.get(f.id) instanceof JsonObject o ? o : null);
    }

    private static JsonObject now() {
        JsonObject set = new JsonObject();
        for (Feature f : Features.all()) set.add(f.id, f.save());
        return set;
    }

    void save() {
        JsonObject set = now();
        // Features of a newer version that were in the file stay in it.
        sets.get(active).entrySet().forEach(e -> {
            if (!set.has(e.getKey())) set.add(e.getKey(), e.getValue());
        });
        sets.put(active, set);
        JsonObject o = new JsonObject();
        o.addProperty("format", 1);
        o.addProperty("on", on);
        o.addProperty("light", light);
        o.add("menuKey", menuKey.save());
        o.addProperty("active", active);
        JsonObject all = new JsonObject();
        sets.forEach(all::add);
        o.add("sets", all);
        Files.write(file, o);
    }

    public boolean on() {
        return on;
    }

    public void on(boolean yes) {
        on = yes;
        Core.changed();
    }

    public boolean light() {
        return light;
    }

    public void light(boolean yes) {
        light = yes;
        Core.changed();
    }

    public Setting.Key menuKey() {
        return menuKey;
    }

    public List<String> sets() {
        return new ArrayList<>(sets.keySet());
    }

    public String active() {
        return active;
    }

    /** Puts away what is now and takes the other set. */
    public void use(String name) {
        if (!sets.containsKey(name) || name.equals(active)) return;
        sets.put(active, now());
        active = name;
        Features.release();
        fill(sets.get(name));
        Core.changed();
    }

    /** A new set that starts as a copy of the one in use. Null: the name does not work. */
    public String add(String wanted) {
        String name = clean(wanted);
        if (name.isEmpty() || sets.containsKey(name) || sets.size() >= MOST) return null;
        JsonObject copy = now();
        sets.put(active, copy);
        sets.put(name, copy.deepCopy());
        active = name;
        Core.changed();
        return name;
    }

    /** The last one stays. */
    public void remove(String name) {
        if (sets.size() < 2 || !sets.containsKey(name)) return;
        if (name.equals(active)) use(sets.keySet().stream().filter(n -> !n.equals(name)).findFirst().orElseThrow());
        sets.remove(name);
        Core.changed();
    }

    /** The set in use starts anew. */
    public void reset() {
        for (Feature f : Features.all()) f.reset();
    }
}
