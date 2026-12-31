package eu.darkbot.mod;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;

/** All texts in German and English. Keys that are missing show themselves, so a test and a look find them. */
public final class Texts {
    private static final Map<String, String> DE = read("de");
    private static final Map<String, String> EN = read("en");
    private static boolean german = true;

    private Texts() {}

    static Map<String, String> read(String language) {
        try (InputStream in = Texts.class.getResourceAsStream("/darkbot/lang/" + language + ".json")) {
            if (in == null) return Map.of();
            JsonObject o = JsonParser.parseReader(new InputStreamReader(in, StandardCharsets.UTF_8)).getAsJsonObject();
            Map<String, String> found = new HashMap<>();
            o.entrySet().forEach(e -> found.put(e.getKey(), e.getValue().getAsString()));
            return found;
        } catch (IOException | RuntimeException e) {
            return Map.of();
        }
    }

    public static void german(boolean yes) {
        german = yes;
    }

    public static boolean german() {
        return german;
    }

    /** `with`: what stands for {0}, {1} … */
    public static String of(String key, Object... with) {
        String text = (german ? DE : EN).get(key);
        if (text == null) return key;
        for (int i = 0; i < with.length; i++) text = text.replace("{" + i + "}", String.valueOf(with[i]));
        return text;
    }

    public static boolean has(String key) {
        return DE.containsKey(key);
    }

    public static String name(Feature f) {
        return of(f.id);
    }

    public static String about(Feature f) {
        return of(f.id + ".text");
    }

    /** The name of a setting: its own one for this feature, or the one all features share („set.colour“). */
    public static String name(Feature f, Setting<?> s) {
        String own = f.id + "." + s.id;
        return has(own) ? of(own) : of("set." + s.id);
    }

    public static String option(Feature f, Setting.Choice c, String option) {
        String own = f.id + "." + c.id + "." + option;
        return has(own) ? of(own) : of("set." + c.id + "." + option);
    }
}
