package eu.darkbot.mod;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;

/** Reads and writes our small JSON files. A broken one is put aside, never overwritten. */
final class Files {
    private static final long MOST = 4 * 1024 * 1024;

    private Files() {}

    /** Null if there is none that can be read. */
    static JsonObject read(Path file) {
        try {
            if (!java.nio.file.Files.isRegularFile(file) || java.nio.file.Files.size(file) > MOST) return null;
            return JsonParser.parseString(java.nio.file.Files.readString(file)).getAsJsonObject();
        } catch (IOException | RuntimeException broken) {
            Path aside = file.resolveSibling(file.getFileName() + ".kaputt");
            try {
                java.nio.file.Files.move(file, aside, StandardCopyOption.REPLACE_EXISTING);
            } catch (IOException stays) {
                Core.log("Could not put " + file.getFileName() + " aside: " + stays);
            }
            return null;
        }
    }

    /** All at once: a crash in between leaves the old file. */
    static void write(Path file, JsonObject o) {
        Path fresh = file.resolveSibling(file.getFileName() + ".neu");
        try {
            java.nio.file.Files.createDirectories(file.getParent());
            java.nio.file.Files.writeString(fresh, new GsonBuilder().setPrettyPrinting().create().toJson(o));
            java.nio.file.Files.move(fresh, file, StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException e) {
            Core.log("Could not save " + file.getFileName() + ": " + e);
        }
    }
}
