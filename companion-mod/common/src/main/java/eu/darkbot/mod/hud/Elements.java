package eu.darkbot.mod.hud;

import static eu.darkbot.mod.hud.LineElement.one;
import static eu.darkbot.mod.hud.Places.Spot.LEFT;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Game;
import eu.darkbot.mod.Setting;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.hud.LineElement.Line;
import eu.darkbot.mod.ui.Canvas;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** All displays. */
public final class Elements {
    private static final long STARTED = System.currentTimeMillis();

    private Elements() {}

    private static long now() {
        return System.currentTimeMillis();
    }

    private static String decimal(double v, int digits) {
        return String.format(Texts.german() ? Locale.GERMANY : Locale.ROOT, "%." + digits + "f", v);
    }

    static String time(long seconds) {
        long h = seconds / 3600;
        String rest = String.format("%02d:%02d", seconds / 60 % 60, seconds % 60);
        return h > 0 ? h + ":" + rest : rest;
    }

    public static final LineElement FPS = new LineElement("fps", true, LEFT, (g, sample) -> one("fps", Integer.toString(g.fps())));

    public static final LineElement PING = new LineElement("ping", true, LEFT, (g, sample) -> {
        int ping = g.ping();
        if (ping < 0 && !sample) return List.of();
        int ms = ping < 0 ? 24 : ping;
        return List.of(new Line(Texts.of("ping.short"), ms + " ms", ms < 100 ? 0 : ms < 200 ? 0xFFFBBF24 : 0xFFFF6B6B));
    });

    public static final class Clicks extends LineElement {
        public final Setting.Choice which = choice("which", "both", "left", "right");

        Clicks() {
            super("cps", false, LEFT, (g, sample) -> Elements.CPS.lines());
        }

        private List<Line> lines() {
            long now = now();
            int left = Core.tracker().clicks(true, now);
            int right = Core.tracker().clicks(false, now);
            return one("cps", which.is("left") ? "" + left : which.is("right") ? "" + right : left + " | " + right);
        }
    }

    public static final Clicks CPS = new Clicks();

    public static final LineElement TPS = new LineElement("tps", false, LEFT, (g, sample) -> {
        double tps = Core.tracker().tps(now());
        if (tps < 0 && !sample) return List.of();
        double shown = tps < 0 ? 20 : tps;
        return List.of(new Line(Texts.of("tps.short"), decimal(shown, 1), shown > 18 ? 0 : shown > 12 ? 0xFFFBBF24 : 0xFFFF6B6B));
    });

    public static final class Clock extends LineElement {
        public final Setting.Toggle seconds = toggle("seconds", false);
        public final Setting.Toggle half = toggle("half", false);

        Clock() {
            super("clock", false, LEFT, (g, sample) -> Elements.CLOCK.lines());
        }

        private List<Line> lines() {
            String shape = half.get() ? (seconds.get() ? "h:mm:ss a" : "h:mm a") : (seconds.get() ? "HH:mm:ss" : "HH:mm");
            return one("clock", LocalTime.now().format(DateTimeFormatter.ofPattern(shape, Locale.ENGLISH)));
        }
    }

    public static final Clock CLOCK = new Clock();

    public static final LineElement DAY = new LineElement("day", false, LEFT, (g, sample) -> {
        if (!g.inWorld() && !sample) return List.of();
        int t = g.dayTicks();
        return one("day", String.format("%d · %02d:%02d", g.day(), (t / 1000 + 6) % 24, t % 1000 * 60 / 1000));
    });

    public static final LineElement PLAYTIME =
        new LineElement("playtime", false, LEFT, (g, sample) -> one("playtime", time((now() - STARTED) / 1000)));

    public static final class Speed extends LineElement {
        public final Setting.Choice unit = choice("unit", "blocks", "kmh");
        public final Setting.Toggle height = toggle("height", false);

        Speed() {
            super("speed", false, LEFT, (g, sample) -> Elements.SPEED.lines());
        }

        private List<Line> lines() {
            double v = Core.tracker().speed(height.get());
            return one("speed", unit.is("kmh") ? decimal(v * 3.6, 1) + " km/h" : decimal(v, 1) + " " + Texts.of("speed.unit"));
        }
    }

    public static final Speed SPEED = new Speed();

    public static final HudElement REACH = (HudElement) new LineElement("reach", false, LEFT, (g, sample) -> {
        double reach = Core.tracker().reach(now());
        return reach < 0 && !sample ? List.of() : one("reach", decimal(reach < 0 ? 3 : reach, 2));
    }).markCareful();

    public static final LineElement COMBO = new LineElement("combo", false, LEFT, (g, sample) -> {
        int combo = Core.tracker().combo(now());
        return combo == 0 && !sample ? List.of() : one("combo", Integer.toString(combo == 0 ? 3 : combo));
    });

    public static final LineElement JUMP_RESET = new LineElement("jumpreset", false, LEFT, (g, sample) -> {
        long ms = Core.tracker().jumpReset();
        if (ms < 0 && !sample) return List.of();
        long shown = ms < 0 ? 45 : ms;
        // Within two ticks it takes away most of the push.
        return List.of(new Line(Texts.of("jumpreset.short"), shown + " ms", shown <= 100 ? 0xFF4ADE80 : 0xFFFBBF24));
    });

    public static final class Coordinates extends LineElement {
        public final Setting.Toggle one = toggle("one", false);
        public final Setting.Toggle biome = toggle("biome", true);
        public final Setting.Toggle direction = toggle("direction", true);
        public final Setting.Toggle nether = toggle("nether", false);

        Coordinates() {
            super("coords", false, LEFT, (g, sample) -> Elements.COORDS.lines(g));
        }

        private List<Line> lines(Game g) {
            if (eu.darkbot.mod.Features.STREAMER.hidesPlace()) return List.of();
            long x = (long) Math.floor(g.x());
            long y = (long) Math.floor(g.y());
            long z = (long) Math.floor(g.z());
            List<Line> lines = new ArrayList<>();
            if (one.get()) {
                lines.add(new Line("XYZ", x + " " + y + " " + z));
            } else {
                lines.add(new Line("X", "" + x));
                lines.add(new Line("Y", "" + y));
                lines.add(new Line("Z", "" + z));
            }
            boolean below = g.dimension().endsWith("the_nether");
            if (nether.get() && (below || g.dimension().endsWith("overworld"))) {
                String there = below ? x * 8 + " " + z * 8 : Math.floorDiv(x, 8) + " " + Math.floorDiv(z, 8);
                lines.add(new Line(Texts.of(below ? "coords.above" : "coords.below"), there));
            }
            if (direction.get()) lines.add(new Line("", Texts.of("dir." + Compass.direction(g.yaw()))));
            if (biome.get() && !g.biome().isEmpty()) lines.add(new Line("", g.biome()));
            return lines;
        }
    }

    public static final Coordinates COORDS = new Coordinates();

    public static final LineElement LIGHT = new LineElement("light", false, LEFT, (g, sample) -> {
        if (!g.inWorld() && !sample) return List.of();
        int block = g.blockLight();
        // On a block light of 0 monsters can appear.
        return List.of(new Line(Texts.of("light.short"), block + " · " + Texts.of("light.sky") + " " + g.skyLight(), block == 0 ? 0xFFFF6B6B : 0));
    });

    public static final LineElement SATURATION = new LineElement("saturation", false, Places.Spot.at(0.5f, 1, 94, -28, 0, 1), (g, sample) ->
        g.inWorld() || sample ? one("saturation", decimal(g.inWorld() ? g.saturation() : 5, 1)) : List.of());

    public static final class Counter extends HudElement {
        private Game.Gear item;

        Counter() {
            super("itemcount", false, Places.Spot.at(0.5f, 1, 118, -1, 0, 1));
        }

        @Override
        protected void prepare(eu.darkbot.mod.ui.Canvas c, Game g, boolean sample) {
            item = g.mainHand();
            if (item == null && sample && !g.sampleArmor().isEmpty()) item = g.sampleArmor().get(0);
            if (item == null || (item.wears() && !sample)) return;
            w = 16 + 3 + c.textWidth("" + item.total()) + 2 * PAD;
            h = 16 + 2;
        }

        @Override
        protected void paint(eu.darkbot.mod.ui.Canvas c) {
            c.item(item.stack(), PAD, 1);
            c.text("" + item.total(), PAD + 19, 5, colour.get(), shadow.get());
        }
    }

    public static final Counter ITEM_COUNT = new Counter();

    public static final LineElement SHIELD = new LineElement("shieldstate", false, Places.Spot.at(0.5f, 0.5f, 0, 28, 0.5f, 0), (g, sample) -> {
        float wait = g.shieldWait();
        if (wait < 0 && !sample) return List.of();
        boolean broken = wait > 0;
        return List.of(new Line(Texts.of("shieldstate.short"), broken ? Math.round(wait * 100) + " %" : Texts.of("shieldstate.ready"), broken ? 0xFFFF6B6B : 0xFF4ADE80));
    });

    public static final LineElement PACKS = new LineElement("packs", false, Places.Spot.RIGHT, (g, sample) ->
        g.packs().stream().limit(6).map(name -> new Line("", name)).toList());

    public static final Compass COMPASS = new Compass();
    public static final KeyStrokes KEYS = new KeyStrokes();
    public static final MouseMove MOUSE = new MouseMove();
    public static final Armor ARMOR = new Armor();
    public static final Effects EFFECTS = new Effects();

    static final List<HudElement> ALL = List.of(
        FPS, PING, CPS, TPS, CLOCK, DAY, PLAYTIME, SPEED, REACH, COMBO, JUMP_RESET, COORDS, COMPASS, ARMOR, KEYS, MOUSE, EFFECTS,
        ITEM_COUNT, SATURATION, SHIELD, LIGHT, PACKS);

    public static List<HudElement> all() {
        return ALL;
    }

    /** Draws those that are on. What fails is switched off and does not disturb the others. */
    public static void paint(Canvas c, boolean example) {
        Places places = new Places(c.width(), c.height());
        for (int turn = 0; turn < 3; turn++) {
            for (HudElement e : ALL) {
                if (e.on() && e.turn() == turn) Core.draws(c, e, () -> e.render(c, Core.game(), places, example));
            }
        }
    }
}
