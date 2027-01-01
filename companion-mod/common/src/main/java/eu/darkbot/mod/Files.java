package eu.darkbot.mod;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.locks.LockSupport;

/** Reads and writes our small JSON files. A broken one is put aside, never overwritten. */
final class Files {
    private static final long MOST = 4 * 1024 * 1024;

    private static final int TRIES = 4;
    /** There, but not to be read or put aside: they stay as they are until the next start. */
    private static final Set<Path> LOCKED = ConcurrentHashMap.newKeySet();

    private Files() {}

    private static String text(Path file) throws IOException {
        for (int i = 1; ; i++) {
            try {
                return java.nio.file.Files.readString(file);
            } catch (java.nio.charset.CharacterCodingException broken) {
                throw broken;
            } catch (IOException busy) {
                // A virus scanner or a backup has it for a moment.
                if (i == TRIES) throw busy;
                LockSupport.parkNanos(50_000_000L);
            }
        }
    }

    private static JsonObject locked(Path file, Object why) {
        LOCKED.add(file);
        Core.log(file.getFileName() + " cannot be read and stays as it is, nothing is saved there: " + why);
        return null;
    }

    /** Null if there is none that can be read. */
    static JsonObject read(Path file) {
        LOCKED.remove(file);
        if (java.nio.file.Files.notExists(file)) return null;
        String text;
        try {
            if (!java.nio.file.Files.isRegularFile(file) || java.nio.file.Files.size(file) > MOST) return locked(file, "no small file");
            text = text(file);
        } catch (java.nio.charset.CharacterCodingException broken) {
            text = "";
        } catch (IOException busy) {
            return locked(file, busy);
        }
        try {
            return JsonParser.parseString(text).getAsJsonObject();
        } catch (RuntimeException broken) {
            Path aside = file.resolveSibling(file.getFileName() + ".kaputt");
            try {
                java.nio.file.Files.move(file, aside, StandardCopyOption.REPLACE_EXISTING);
            } catch (IOException stays) {
                return locked(file, stays);
            }
            return null;
        }
    }

    /** All at once: a crash in between leaves the old file. */
    static void write(Path file, JsonObject o) {
        if (LOCKED.contains(file)) return;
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
