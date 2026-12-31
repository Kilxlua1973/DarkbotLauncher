package eu.darkbot.mod;

import eu.darkbot.mod.hud.Elements;
import eu.darkbot.mod.hud.HudElement;
import eu.darkbot.mod.link.Launcher;
import eu.darkbot.mod.ui.Canvas;
import eu.darkbot.mod.ui.Editor;
import eu.darkbot.mod.ui.Theme;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Consumer;

/** Holds everything together. The part for a Minecraft version calls it: at the start, in every tick and frame, for every key. */
public final class Core {
    private static final long SAVE_AFTER = 1500;

    private static Game game;
    private static Config config;
    private static Waypoints waypoints;
    private static Launcher launcher = Launcher.NONE;
    private static final Tracker TRACKER = new Tracker();
    private static Consumer<String> log = System.out::println;
    private static long changedAt;
    private static boolean wasInWorld;
    private static long lastFrame;

    private Core() {}

    /** `built`: the features this version has; `env`: where the launcher left its address. */
    public static void start(Game g, Set<String> built, Map<String, String> env, Consumer<String> logger) {
        log = logger;
        Texts.german(g.german());
        Features.ready(built);
        config = new Config(g.folder().resolve("menue.json"));
        waypoints = new Waypoints(g.folder().resolve("wegpunkte.json"));
        changedAt = 0;
        game = g;
        launcher = Launcher.connect(env, g.version(), logger);
    }

    static void log(String line) {
        log.accept("[DarkBot] " + line);
    }

    public static Game game() {
        return game;
    }

    public static Config config() {
        return config;
    }

    public static Tracker tracker() {
        return TRACKER;
    }

    public static Waypoints waypoints() {
        return waypoints;
    }

    public static Launcher launcher() {
        return launcher;
    }

    static boolean on() {
        return game != null && config.on();
    }

    public static Theme theme() {
        return config.light() ? Theme.LIGHT : Theme.DARK;
    }

    /** Something was set: it is saved a little later, when nobody drags a slider any more. */
    static void changed() {
        if (game != null) changedAt = System.currentTimeMillis();
    }

    public static void save() {
        if (changedAt == 0) return;
        changedAt = 0;
        config.save();
    }

    /** 20 times a second. */
    public static void tick() {
        if (game == null) return;
        boolean inWorld = game.inWorld();
        if (inWorld != wasInWorld) {
            wasInWorld = inWorld;
            TRACKER.reset();
            Features.release();
        }
        if (inWorld) TRACKER.position(game.x(), game.y(), game.z());
        TRACKER.tick();
        for (Feature f : Features.all()) if (f.on() && inWorld) f.tick(game);
        if (changedAt != 0 && System.currentTimeMillis() - changedAt > SAVE_AFTER) save();
    }

    /** Every frame, on top of what Minecraft shows. */
    public static void frame(Canvas c) {
        if (!on() || !game.inWorld()) return;
        marks(c);
        if (Features.CROSSHAIR.on() && game.camera() == 0) Crosshairs.paint(c, Features.CROSSHAIR);
        if (Editor.isOpen()) return;
        for (HudElement e : Elements.all()) if (e.on()) e.render(c, game, false);
    }

    /** Waypoints and the lines above things in the world. */
    private static void marks(Canvas c) {
        if (Features.WAYPOINTS.on() && Features.WAYPOINTS.seen.get() && !Features.STREAMER.hidesPlace()) {
            for (Waypoints.Point p : waypoints.here(game)) {
                Game.Spot s = game.spot(p.x() + 0.5, p.y() + 1.5, p.z() + 0.5);
                if (s == null) continue;
                String name = p.name() + " " + Math.round(s.distance()) + " m";
                float w = c.textWidth(name);
                c.fill(s.x() - 2, s.y() - 2, 4, 4, p.colour());
                c.fill(s.x() - w / 2 - 2, s.y() + 5, w + 4, 11, 0x80000000);
                c.text(name, s.x() - w / 2, s.y() + 7, p.colour() | 0xFF000000, true);
            }
        }
        for (Game.Label l : game.labels()) {
            Game.Spot s = game.spot(l.x(), l.y(), l.z());
            if (s == null) continue;
            float size = (float) Math.max(0.5, Math.min(1, 8 / Math.max(1, s.distance())));
            c.push();
            c.move(s.x(), s.y());
            c.scale(size);
            float w = c.textWidth(l.text());
            c.fill(-w / 2 - 2, -2, w + 4, 11, 0x80000000);
            c.text(l.text(), -w / 2, 0, l.colour(), true);
            c.pop();
        }
    }

    /** Seconds since this was asked last, for what moves by itself. */
    public static double passed() {
        long now = System.nanoTime();
        double s = lastFrame == 0 ? 0 : Math.min(0.25, (now - lastFrame) / 1e9);
        lastFrame = now;
        return s;
    }

    /** A key (or mouse button) goes down or up. True: Minecraft does not get it. */
    public static boolean key(int code, boolean down) {
        if (game == null) return false;
        if (game.windowOpen()) {
            // What was held when the window opened must be let go.
            if (!down) for (Feature f : Features.all()) if (f.on()) f.key(code, false);
            return false;
        }
        if (down && config.menuKey.is(code)) {
            game.show(new Editor());
            return true;
        }
        for (Feature f : Features.all()) if (f.on() && f.key(code, down)) return true;
        return false;
    }

    /** One of our windows or one of the game opened. */
    public static void windowOpened() {
        if (game != null) Features.release();
    }

    static void markHere() {
        int n = waypoints.ofWorld(game).size() + 1;
        Waypoints.Point p = waypoints.add(game, Texts.of("waypoints.new", n), (int) Math.floor(game.x()), (int) Math.floor(game.y()), (int) Math.floor(game.z()));
        if (p != null) game.message(Texts.of("waypoints.added", p.name()));
    }

    public static void died() {
        if (on() && Features.WAYPOINTS.on() && Features.WAYPOINTS.death.get()) waypoints.died(game);
    }

    static List<HudElement> displays() {
        return Elements.all();
    }
}
