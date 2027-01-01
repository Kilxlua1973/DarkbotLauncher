package eu.darkbot.mod;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import eu.darkbot.mod.ui.Theme;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/** Places somebody wants to find again. Each belongs to one world or server and one dimension. */
public final class Waypoints {
    /** `shown`: marked in the world and on the compass. */
    public record Point(String world, String dimension, String name, int x, int y, int z, int colour, boolean shown) {
        Point shown(boolean yes) {
            return new Point(world, dimension, name, x, y, z, colour, yes);
        }

        public Point named(String other) {
            return new Point(world, dimension, other, x, y, z, colour, shown);
        }

        public Point coloured(int other) {
            return new Point(world, dimension, name, x, y, z, other, shown);
        }
    }

    static final int MOST = 500;

    private final Path file;
    private final List<Point> all = new ArrayList<>();

    Waypoints(Path file) {
        this.file = file;
        JsonObject o = Files.read(file);
        if (o == null || !(o.get("points") instanceof JsonArray list)) return;
        for (JsonElement e : list) {
            try {
                JsonObject p = e.getAsJsonObject();
                Integer colour = Setting.Colour.parse(p.get("colour").getAsString());
                all.add(new Point(
                    p.get("world").getAsString(),
                    p.get("dimension").getAsString(),
                    clean(p.get("name").getAsString()),
                    p.get("x").getAsInt(),
                    p.get("y").getAsInt(),
                    p.get("z").getAsInt(),
                    colour == null ? 0xFFFF2D46 : colour,
                    p.get("shown").getAsBoolean()));
            } catch (RuntimeException broken) {
                // One bad line does not take the others away.
            }
            if (all.size() == MOST) break;
        }
    }

    private static String clean(String name) {
        String s = name.replaceAll("[\\p{Cntrl}\\u00a7]", "").strip();
        return s.length() > 32 ? s.substring(0, 32) : s;
    }

    /** What tells the worlds apart: „server:play.example.org“, „realm:12“ or „world:My world“. */
    static String key(Game g) {
        if (g.realm() != null) return "realm:" + g.realm();
        return g.server() != null ? "server:" + g.server().toLowerCase(java.util.Locale.ROOT) : "world:" + g.world();
    }

    /** All of this world, in every dimension. */
    public List<Point> ofWorld(Game g) {
        String world = key(g);
        return all.stream().filter(p -> p.world.equals(world)).toList();
    }

    /** The ones to be seen here and now. */
    public List<Point> here(Game g) {
        if (!g.inWorld() || !Features.WAYPOINTS.on()) return List.of();
        String dimension = g.dimension();
        return ofWorld(g).stream().filter(p -> p.shown && p.dimension.equals(dimension)).toList();
    }

    public Point add(Game g, String name, int x, int y, int z) {
        if (all.size() >= MOST) return null;
        int colour = Theme.hsb(all.size() * 47 % 360, 0.75f, 1);
        Point p = new Point(key(g), g.dimension(), clean(name), x, y, z, colour, true);
        all.add(p);
        save();
        return p;
    }

    /** The last place of death: only one per world is kept. */
    void died(Game g) {
        String world = key(g);
        String name = Texts.of("waypoints.death");
        all.removeIf(p -> p.world.equals(world) && (p.name.equals(name)));
        add(g, name, (int) Math.floor(g.x()), (int) Math.floor(g.y()), (int) Math.floor(g.z()));
    }

    public void replace(Point old, Point with) {
        int i = all.indexOf(old);
        if (i < 0) return;
        all.set(i, with.named(clean(with.name)));
        save();
    }

    public void toggle(Point p) {
        replace(p, p.shown(!p.shown));
    }

    public void remove(Point p) {
        all.remove(p);
        save();
    }

    private void save() {
        JsonArray list = new JsonArray();
        for (Point p : all) {
            JsonObject o = new JsonObject();
            o.addProperty("world", p.world);
            o.addProperty("dimension", p.dimension);
            o.addProperty("name", p.name);
            o.addProperty("x", p.x);
            o.addProperty("y", p.y);
            o.addProperty("z", p.z);
            o.addProperty("colour", String.format("#%08X", p.colour));
            o.addProperty("shown", p.shown);
            list.add(o);
        }
        JsonObject o = new JsonObject();
        o.addProperty("format", 1);
        o.add("points", list);
        Files.write(file, o);
    }
}
