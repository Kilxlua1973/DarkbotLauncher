package eu.darkbot.mod;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import eu.darkbot.mod.ui.OpenCanvas;
import eu.darkbot.mod.ui.Picture;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.HashMap;
import java.util.Map;
import java.util.zip.ZipFile;
import javax.imageio.ImageIO;

/**
 * Draws into a picture, so our windows can be looked at without the game. The letters come from a Minecraft that lies on this
 * computer (system property „minecraft“); without one every letter is a block of six pixels.
 */
final class PaintCanvas extends OpenCanvas {
    private record Glyph(BufferedImage from, int x, int y, int w, int h, float scale, int ascent, int advance) {}

    private record State(float x, float y, float scale) {}

    private static final Map<Integer, Glyph> LETTERS = new HashMap<>();
    static boolean letters;

    static {
        String jar = System.getProperty("minecraft");
        if (jar != null) {
            try (ZipFile zip = new ZipFile(jar)) {
                try (InputStream in = zip.getInputStream(zip.getEntry("assets/minecraft/font/include/default.json"))) {
                    JsonObject o = JsonParser.parseReader(new InputStreamReader(in, StandardCharsets.UTF_8)).getAsJsonObject();
                    for (JsonElement e : o.getAsJsonArray("providers")) read(zip, e.getAsJsonObject());
                    letters = true;
                }
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        }
    }

    private static void read(ZipFile zip, JsonObject p) throws IOException {
        if (!p.get("type").getAsString().equals("bitmap")) return;
        String file = p.get("file").getAsString().replace("minecraft:", "");
        BufferedImage image;
        try (InputStream in = zip.getInputStream(zip.getEntry("assets/minecraft/textures/" + file))) {
            image = ImageIO.read(in);
        }
        JsonArray rows = p.getAsJsonArray("chars");
        int height = p.has("height") ? p.get("height").getAsInt() : 8;
        int columns = rows.get(0).getAsString().codePointCount(0, rows.get(0).getAsString().length());
        int w = image.getWidth() / columns;
        int h = image.getHeight() / rows.size();
        float scale = (float) height / h;
        for (int r = 0; r < rows.size(); r++) {
            int[] line = rows.get(r).getAsString().codePoints().toArray();
            for (int c = 0; c < line.length; c++) {
                if (line[c] == 0 || line[c] == ' ' || LETTERS.containsKey(line[c])) continue;
                int wide = 0;
                for (int x = 0; x < w; x++) for (int y = 0; y < h; y++) if (image.getRGB(c * w + x, r * h + y) >>> 24 != 0) wide = x + 1;
                LETTERS.put(line[c], new Glyph(image, c * w, r * h, w, h, scale, p.get("ascent").getAsInt(), (int) (0.5 + wide * scale) + 1));
            }
        }
    }

    final BufferedImage image;
    private final int pixels;
    private final ArrayDeque<State> states = new ArrayDeque<>();
    private final ArrayDeque<int[]> clips = new ArrayDeque<>();
    private State now = new State(0, 0, 1);
    /** Everything drawn, in GUI units: left, top, right, bottom. */
    final float[] touched = {Float.MAX_VALUE, Float.MAX_VALUE, -Float.MAX_VALUE, -Float.MAX_VALUE};
    int texts;
    final java.util.List<String> written = new java.util.ArrayList<>();

    PaintCanvas(int width, int height, int pixels) {
        image = new BufferedImage(width * pixels, height * pixels, BufferedImage.TYPE_INT_ARGB);
        this.pixels = pixels;
    }

    void save(Path file) throws IOException {
        ImageIO.write(image, "png", file.toFile());
    }

    /** A meadow and a sky, so half transparent things can be judged. */
    void world() {
        for (int y = 0; y < image.getHeight(); y++) {
            for (int x = 0; x < image.getWidth(); x++) {
                boolean sky = y < image.getHeight() * 0.55 + 14 * Math.sin(x / 90.0);
                int shade = ((x / 8 * 31 + y / 8 * 17) % 7) * 3;
                image.setRGB(x, y, sky ? 0xFF7FA8E0 - y / 8 * 0x010100 : 0xFF000000 | 0x4F7F3A + shade * 0x010101);
            }
        }
    }

    @Override public int width() { return image.getWidth() / pixels; }
    @Override public int height() { return image.getHeight() / pixels; }
    @Override public int pixels() { return pixels; }

    private void dot(int x, int y, int argb) {
        if (x < 0 || y < 0 || x >= image.getWidth() || y >= image.getHeight()) return;
        int[] c = clips.peekLast();
        if (c != null && (x < c[0] || y < c[1] || x >= c[2] || y >= c[3])) return;
        int a = argb >>> 24;
        if (a == 0) return;
        int old = image.getRGB(x, y);
        int out = 0xFF000000;
        for (int s = 0; s < 24; s += 8) out |= ((argb >> s & 255) * a + (old >> s & 255) * (255 - a)) / 255 << s;
        image.setRGB(x, y, out);
    }

    private void touch(float x, float y, float w, float h) {
        if (!clips.isEmpty()) return;
        touched[0] = Math.min(touched[0], x / pixels);
        touched[1] = Math.min(touched[1], y / pixels);
        touched[2] = Math.max(touched[2], (x + w) / pixels);
        touched[3] = Math.max(touched[3], (y + h) / pixels);
    }

    private float sx(float x) { return (now.x + x * now.scale) * pixels; }
    private float sy(float y) { return (now.y + y * now.scale) * pixels; }

    @Override
    public void fill(float x, float y, float w, float h, int argb) {
        if (w <= 0 || h <= 0 || argb >>> 24 == 0) return;
        touch(sx(x), sy(y), w * now.scale * pixels, h * now.scale * pixels);
        // As a graphics card does it: a dot counts if its middle is inside.
        for (int py = (int) Math.ceil(sy(y) - 0.5f); py < sy(y + h) - 0.5f; py++) {
            for (int px = (int) Math.ceil(sx(x) - 0.5f); px < sx(x + w) - 0.5f; px++) dot(px, py, argb);
        }
    }

    @Override
    public void text(String s, float x, float y, int argb, boolean shadow) {
        texts++;
        written.add(s);
        touch(sx(x), sy(y), textWidth(s) * now.scale * pixels, 8 * now.scale * pixels);
        if (shadow) letters(s, x + 1, y + 1, argb & 0xFF000000 | (argb & 0xFCFCFC) >> 2);
        letters(s, x, y, argb);
    }

    private void letters(String s, float x, float y, int argb) {
        for (int c : s.codePoints().toArray()) {
            Glyph g = LETTERS.get(c);
            if (g == null) {
                if (c != ' ') for (int i = 0; i < 5; i++) block(x + i, y + 1, 1, 6, argb);
                x += c == ' ' ? 4 : 6;
                continue;
            }
            float top = y + 7 - g.ascent;
            for (int gy = 0; gy < g.h; gy++) {
                for (int gx = 0; gx < g.w; gx++) {
                    if (g.from.getRGB(g.x + gx, g.y + gy) >>> 24 != 0) block(x + gx * g.scale, top + gy * g.scale, g.scale, g.scale, argb);
                }
            }
            x += g.advance;
        }
    }

    private void block(float x, float y, float w, float h, int argb) {
        for (int py = (int) Math.ceil(sy(y) - 0.5f); py < sy(y + h) - 0.5f; py++) {
            for (int px = (int) Math.ceil(sx(x) - 0.5f); px < sx(x + w) - 0.5f; px++) dot(px, py, argb);
        }
    }

    @Override
    public int textWidth(String s) {
        int w = 0;
        for (int c : s.codePoints().toArray()) {
            Glyph g = LETTERS.get(c);
            w += c == ' ' ? 4 : g == null ? 6 : g.advance;
        }
        return w;
    }

    @Override protected void opened() { states.addLast(now); }
    @Override protected void closed() { now = states.removeLast(); }
    @Override public void move(float x, float y) { now = new State(now.x + x * now.scale, now.y + y * now.scale, now.scale); }
    @Override public void scale(float factor) { now = new State(now.x, now.y, now.scale * factor); }

    boolean clean() {
        return states.isEmpty() && clips.isEmpty();
    }

    @Override
    protected void clipped(float x, float y, float w, float h) {
        clips.addLast(new int[] {(int) Math.floor(sx(x)), (int) Math.floor(sy(y)), (int) Math.ceil(sx(x + w)), (int) Math.ceil(sy(y + h))});
    }

    @Override protected void unclipped() { clips.removeLast(); }

    @Override
    public void item(Object stack, float x, float y) {
        fill(x + 2, y + 2, 12, 12, 0xFF000000 | stack.hashCode() * 2654435 & 0x7F7F7F | 0x404040);
    }

    @Override
    public void sprite(Object sprite, float x, float y, float size) {
        fill(x + 2, y + 2, size - 4, size - 4, 0xFF000000 | sprite.hashCode() * 2654435 & 0x7F7F7F | 0x606060);
    }

    @Override
    public void picture(Picture p, float x, float y, float w, float h, int tint) {
        float fx = w / p.width();
        float fy = h / p.height();
        touch(sx(x), sy(y), w * now.scale * pixels, h * now.scale * pixels);
        for (int j = 0; j < p.height(); j++) {
            for (int i = 0; i < p.width(); i++) if (p.argb()[j * p.width() + i] >>> 24 != 0) block(x + i * fx, y + j * fy, fx, fy, tint);
        }
    }

    @Override
    public void face(String uuid, float x, float y, float size) {
        fill(x, y, size, size, 0xFFB98A6A);
        fill(x, y, size, size / 4, 0xFF4A3020);
        fill(x + size / 4, y + size / 2, size / 8, size / 8, 0xFF303060);
        fill(x + size * 5 / 8, y + size / 2, size / 8, size / 8, 0xFF303060);
    }
}
