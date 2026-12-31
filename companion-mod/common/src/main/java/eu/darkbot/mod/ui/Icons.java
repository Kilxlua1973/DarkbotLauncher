package eu.darkbot.mod.ui;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;

/** Our own pixel pictures, the same as in the launcher: in the file a name and twelve lines of dots each. */
public final class Icons {
    static final int SIZE = 12;
    private static final Map<String, Picture> ALL = read();

    private Icons() {}

    private static Map<String, Picture> read() {
        Map<String, Picture> found = new HashMap<>();
        try (InputStream in = Icons.class.getResourceAsStream("/darkbot/icons.txt")) {
            if (in == null) return found;
            BufferedReader lines = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            for (String name = lines.readLine(); name != null && !name.isBlank(); name = lines.readLine()) {
                int[] argb = new int[SIZE * SIZE];
                for (int y = 0; y < SIZE; y++) {
                    String row = lines.readLine();
                    for (int x = 0; x < SIZE; x++) argb[y * SIZE + x] = row.charAt(x) == '#' ? 0xFFFFFFFF : 0;
                }
                found.put(name, new Picture("icon/" + name, SIZE, SIZE, argb));
            }
        } catch (IOException e) {
            // Without pictures everything still works.
        }
        return found;
    }

    public static boolean has(String name) {
        return ALL.containsKey(name);
    }

    public static Picture of(String name) {
        Picture found = ALL.get(name);
        return found != null ? found : new Picture("icon/none", 1, 1, new int[1]);
    }
}
