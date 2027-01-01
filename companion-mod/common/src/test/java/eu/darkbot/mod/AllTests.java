package eu.darkbot.mod;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import eu.darkbot.mod.hud.Box;
import eu.darkbot.mod.hud.Elements;
import eu.darkbot.mod.hud.HudElement;
import eu.darkbot.mod.hud.Movable;
import eu.darkbot.mod.hud.Places;
import eu.darkbot.mod.link.Launcher;
import eu.darkbot.mod.ui.Editor;
import eu.darkbot.mod.ui.Icons;
import eu.darkbot.mod.ui.Menu;
import eu.darkbot.mod.ui.Theme;
import eu.darkbot.mod.ui.Ui;
import eu.darkbot.mod.ui.View;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CompletionException;
import java.util.concurrent.TimeUnit;

/** All tests of the common part, without the game and without a test library: `java … eu.darkbot.mod.AllTests`. */
public final class AllTests {
    interface Body {
        void run() throws Exception;
    }

    private static int passed;
    private static final List<String> FAILED = new ArrayList<>();
    private static Path folder;

    static void test(String name, Body body) {
        try {
            folder = java.nio.file.Files.createTempDirectory("darkbot-mod");
            body.run();
            passed++;
        } catch (Throwable e) {
            FAILED.add(name);
            System.out.println("NICHT OK: " + name);
            e.printStackTrace(System.out);
        } finally {
            clean(folder);
        }
    }

    private static void clean(Path p) {
        try (var all = java.nio.file.Files.walk(p)) {
            all.sorted((a, b) -> b.compareTo(a)).forEach(f -> f.toFile().delete());
        } catch (IOException e) {
            System.out.println("Bleibt liegen: " + p);
        }
    }

    static void yes(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }

    static void same(Object wanted, Object is) {
        if (!java.util.Objects.equals(wanted, is)) throw new AssertionError("erwartet " + wanted + ", war " + is);
    }

    static void near(double wanted, double is, double by) {
        if (Math.abs(wanted - is) > by) throw new AssertionError("erwartet " + wanted + ", war " + is);
    }

    static final Set<String> EVERYTHING = new HashSet<>();

    static {
        for (Feature f : Features.all()) EVERYTHING.add(f.id);
    }

    /** A game that has just started, with nothing set yet. */
    static FakeGame start() {
        FakeGame g = new FakeGame(folder);
        Core.start(g, EVERYTHING, Map.of(), line -> {});
        return g;
    }

    public static void main(String[] args) throws Exception {
        settings();
        files();
        texts();
        numbers();
        waypoints();
        displays();
        keys();
        comfort();
        link();
        games();
        windows();
        if (System.getProperty("bilder") != null) Look.paint(Path.of(System.getProperty("bilder")));
        System.out.println(passed + " Tests bestanden, " + FAILED.size() + " nicht" + (FAILED.isEmpty() ? "" : ": " + FAILED));
        System.exit(FAILED.isEmpty() ? 0 : 1);
    }

    private static void settings() {
        test("Zahlen bleiben im erlaubten Bereich und im Raster", () -> {
            var n = new Setting.Number("n", 4, 1.5, 20, 0.5, "×");
            n.set(3.3);
            same(3.5, n.get());
            n.set(900.0);
            same(20.0, n.get());
            n.set(-4.0);
            same(1.5, n.get());
            n.set(Double.NaN);
            same(4.0, n.get());
            same("4×", n.text());
            n.set(1.5);
            same("1.5×", n.text());
        });
        test("Unsinn aus einer Datei wird zum Standard", () -> {
            var c = new Setting.Choice("c", "a", "b");
            c.load(JsonParser.parseString("\"x\""));
            same("a", c.get());
            c.load(JsonParser.parseString("\"b\""));
            same("b", c.get());
            c.load(JsonParser.parseString("{\"a\":1}"));
            same("a", c.get());
            var t = new Setting.Toggle("t", true);
            t.load(JsonParser.parseString("3"));
            same(true, t.get());
            var colour = new Setting.Colour("f", 0xFF112233);
            colour.load(JsonParser.parseString("\"#80FF0000\""));
            same(0x80FF0000, colour.get());
            colour.load(JsonParser.parseString("\"rot\""));
            same(0xFF112233, colour.get());
            var key = new Setting.Key("k", 'C');
            key.load(JsonParser.parseString("99999"));
            same((int) 'C', key.get());
            var number = new Setting.Number("n", 5, 0, 10, 1, "");
            number.load(JsonParser.parseString("1e400"));
            same(5.0, number.get());
        });
        test("Farben hin und zurück", () -> {
            for (int argb : new int[] {0xFFFF2D46, 0x8033CC10, 0xFF000000, 0xFFFFFFFF}) same(argb, Setting.Colour.parse(String.format("#%08X", argb)));
            for (int rgb : new int[] {0xFFFF2D46, 0xFF4ADE80, 0xFF8E0E1F, 0xFFFFFFFF, 0xFF000000}) {
                float[] hsb = Theme.hsb(rgb);
                int back = Theme.hsb(hsb[0], hsb[1], hsb[2]);
                for (int s = 0; s < 24; s += 8) near(rgb >> s & 255, back >> s & 255, 1);
            }
        });
    }

    private static void files() {
        test("Einstellungen überleben einen Neustart", () -> {
            FakeGame g = start();
            Features.CROSSHAIR.set(true);
            Features.CROSSHAIR.length.set(9.0);
            Features.CROSSHAIR.colour.set(0xFF00FF00);
            Core.config().light(true);
            Core.config().menuKey().set((int) 'M');
            Core.save();
            Features.CROSSHAIR.reset();
            Core.start(g, EVERYTHING, Map.of(), line -> {});
            yes(Features.CROSSHAIR.chosen(), "an");
            same(9.0, Features.CROSSHAIR.length.get());
            same(0xFF00FF00, Features.CROSSHAIR.colour.get());
            yes(Core.config().light(), "hell");
            same((int) 'M', Core.config().menuKey().get());
        });
        test("Eine kaputte Datei kommt zur Seite, nichts stürzt ab", () -> {
            java.nio.file.Files.writeString(folder.resolve("menue.json"), "{ kaputt");
            java.nio.file.Files.writeString(folder.resolve("wegpunkte.json"), "[1,2]");
            start();
            yes(java.nio.file.Files.exists(folder.resolve("menue.json.kaputt")), "aufgehoben");
            yes(java.nio.file.Files.exists(folder.resolve("wegpunkte.json.kaputt")), "auch die Wegpunkte");
            same("Standard", Core.config().active());
        });
        test("Vorlagen: anlegen, wechseln, löschen; die letzte bleibt", () -> {
            start();
            Features.ZOOM.factor.set(6.0);
            same("PvP", Core.config().add(" PvP\n"));
            same(null, Core.config().add("PvP"));
            same(null, Core.config().add("  "));
            Features.ZOOM.factor.set(10.0);
            Core.config().use("Standard");
            same(6.0, Features.ZOOM.factor.get());
            Core.config().use("PvP");
            same(10.0, Features.ZOOM.factor.get());
            Core.config().remove("PvP");
            same("Standard", Core.config().active());
            same(6.0, Features.ZOOM.factor.get());
            Core.config().remove("Standard");
            same(List.of("Standard"), Core.config().sets());
        });
        test("Was eine neuere Fassung gespeichert hat, bleibt in der Datei", () -> {
            java.nio.file.Files.writeString(folder.resolve("menue.json"),
                "{\"format\":1,\"active\":\"Standard\",\"sets\":{\"Standard\":{\"zukunft\":{\"on\":true}}}}");
            start();
            Features.ZOOM.set(false);
            Core.save();
            JsonObject o = JsonParser.parseString(java.nio.file.Files.readString(folder.resolve("menue.json"))).getAsJsonObject();
            yes(o.getAsJsonObject("sets").getAsJsonObject("Standard").getAsJsonObject("zukunft").get("on").getAsBoolean(), "noch da");
        });
        test("Gespeichert wird erst kurz nach der letzten Änderung, und nur dann", () -> {
            start();
            Core.tick();
            yes(!java.nio.file.Files.exists(folder.resolve("menue.json")), "noch nichts geändert");
            Features.FULLBRIGHT.set(true);
            Core.tick();
            yes(!java.nio.file.Files.exists(folder.resolve("menue.json")), "noch nicht");
            Core.save();
            yes(java.nio.file.Files.exists(folder.resolve("menue.json")), "jetzt");
        });
    }

    private static void texts() {
        test("Für alles gibt es Texte in beiden Sprachen", () -> {
            Map<String, String> de = Texts.read("de");
            Map<String, String> en = Texts.read("en");
            same(de.keySet(), en.keySet());
            yes(de.size() > 300, "gelesen");
            List<String> missing = new ArrayList<>();
            for (Feature f : Features.all()) {
                for (String key : new String[] {f.id, f.id + ".text"}) if (!de.containsKey(key)) missing.add(key);
                for (Setting<?> s : f.shown()) {
                    if (!de.containsKey(f.id + "." + s.id) && !de.containsKey("set." + s.id)) missing.add(f.id + "." + s.id);
                    if (!(s instanceof Setting.Choice c)) continue;
                    for (String o : c.options) {
                        if (!de.containsKey(f.id + "." + c.id + "." + o) && !de.containsKey("set." + c.id + "." + o)) missing.add(f.id + "." + c.id + "." + o);
                    }
                }
            }
            same(List.of(), missing);
            for (String key : de.keySet()) {
                for (int i = 0; i < 3; i++) same(de.get(key).contains("{" + i + "}"), en.get(key).contains("{" + i + "}"));
            }
        });
        test("Jede Funktion hat eine eigene Kennung und ein Bild", () -> {
            Set<String> ids = new HashSet<>();
            for (Feature f : Features.all()) yes(ids.add(f.id), "doppelt: " + f.id);
            for (Feature f : Features.all()) yes(Icons.has(Menu.icon(f)), "ohne Bild: " + f.id);
        });
    }

    private static void numbers() {
        test("Klicks der letzten Sekunde", () -> {
            Tracker t = new Tracker();
            for (int i = 0; i < 12; i++) t.click(true, 1000 + i * 100);
            t.click(false, 2000);
            same(10, t.clicks(true, 2100));
            same(1, t.clicks(false, 2100));
            same(0, t.clicks(true, 4000));
        });
        test("Tempo, und ein Sprung durch die Welt ist keins", () -> {
            Tracker t = new Tracker();
            t.position(0, 0, 0);
            t.position(0.2806, 0, 0);
            near(5.61, t.speed(false), 0.01);
            t.position(0.2806, 0.5, 0);
            near(0, t.speed(false), 0.001);
            near(10, t.speed(true), 0.001);
            t.position(5000, 0, 0);
            same(0.0, t.speed(true));
        });
        test("Treffer in Folge, bis man selbst getroffen wird", () -> {
            Tracker t = new Tracker();
            t.hit(2.9, 1000);
            t.hit(2.7, 1500);
            same(2, t.combo(1600));
            near(2.7, t.reach(1600), 0.001);
            t.hurt(1700);
            same(0, t.combo(1700));
            t.jump(1780);
            same(80L, t.jumpReset());
            same(0, t.combo(9000));
            yes(t.reach(9000) < 0, "zu lange her");
        });
        test("Tempo des Servers", () -> {
            Tracker t = new Tracker();
            yes(t.tps(0) < 0, "unbekannt");
            for (int i = 0; i < 8; i++) t.timePacket(i * 2000L);
            near(10, t.tps(14_100), 0.01);
            t.reset();
            for (int i = 0; i < 8; i++) t.timePacket(i * 1000L);
            near(20, t.tps(7100), 0.01);
            yes(t.tps(17_000) < 10, "er hängt");
        });
    }

    private static void waypoints() {
        test("Wegpunkte gehören zu ihrer Welt und bleiben erhalten", () -> {
            FakeGame g = start();
            Core.waypoints().add(g, "Haus\n\u00a7c", 10, 64, -20);
            same("Hausc", Core.waypoints().ofWorld(g).get(0).name());
            g.server = "PLAY.example.org";
            same(1, Core.waypoints().here(g).size());
            g.dimension = "minecraft:the_nether";
            same(0, Core.waypoints().here(g).size());
            same(1, Core.waypoints().ofWorld(g).size());
            g.server = null;
            g.world = "Neue Welt";
            same(0, Core.waypoints().ofWorld(g).size());
            Core.start(g, EVERYTHING, Map.of(), line -> {});
            g.server = "play.example.org";
            g.dimension = "minecraft:overworld";
            same(1, Core.waypoints().here(g).size());
            Core.waypoints().toggle(Core.waypoints().ofWorld(g).get(0));
            same(0, Core.waypoints().here(g).size());
            Core.waypoints().remove(Core.waypoints().ofWorld(g).get(0));
            same(0, Core.waypoints().ofWorld(g).size());
        });
        test("Nur der letzte Tod wird gemerkt", () -> {
            FakeGame g = start();
            Core.died();
            g.x = 500;
            Core.died();
            same(1, Core.waypoints().ofWorld(g).size());
            same(500, Core.waypoints().ofWorld(g).get(0).x());
            Features.WAYPOINTS.death.set(false);
            g.x = 900;
            Core.died();
            same(500, Core.waypoints().ofWorld(g).get(0).x());
        });
        test("Die Taste merkt sich den Ort", () -> {
            FakeGame g = start();
            yes(Core.key('B', true), "genommen");
            same(1, Core.waypoints().here(g).size());
            same(-313, Core.waypoints().here(g).get(0).z());
            yes(g.said.get(0).contains("Wegpunkt 1"), "gesagt");
        });
    }

    /** The point that must not move: top middle, right middle, bottom left. */
    private static float[] corner(Box b, int which) {
        return switch (which) {
            case 0 -> new float[] {b.x() + b.w() / 2, b.y()};
            case 1 -> new float[] {b.x() + b.w(), b.y() + b.h() / 2};
            default -> new float[] {b.x(), b.y() + b.h()};
        };
    }

    private static void displays() {
        test("Alle Anzeigen zeichnen sich, mit und ohne Beispiele, und hinterlassen nichts", () -> {
            FakeGame g = start();
            for (HudElement e : Elements.all()) {
                e.set(true);
                for (boolean sample : new boolean[] {true, false}) {
                    PaintCanvas c = new PaintCanvas(480, 270, 1);
                    e.render(c, g, new Places(480, 270), sample);
                    yes(c.clean(), e.id + " lässt etwas offen");
                    if (sample) yes(c.touched[2] > c.touched[0], e.id + " zeigt kein Beispiel");
                    if (c.touched[2] < c.touched[0]) continue;
                    yes(c.touched[0] >= -0.01 && c.touched[1] >= -0.01 && c.touched[2] <= 481.01 && c.touched[3] <= 271.01, e.id + " ragt hinaus: " + java.util.Arrays.toString(c.touched));
                }
            }
        });
        test("Alles Bewegliche geht dorthin, wohin man es zieht, und bleibt im Fenster", () -> {
            start();
            for (Feature f : Features.all()) f.set(true);
            PaintCanvas c = new PaintCanvas(480, 270, 1);
            Editor editor = new Editor();
            editor.behind(c);
            editor.closed();
            for (Movable m : Features.movable()) {
                Box b = m.box(480, 270);
                if (b == null) continue;
                m.moveTo(30, 40, 480, 270);
                Box moved = m.box(480, 270);
                near(Math.max(0, Math.min(30, 480 - b.w())), moved.x(), 0.6);
                near(Math.max(0, Math.min(40, 270 - b.h())), moved.y(), 0.6);
                m.moveTo(9999, 9999, 480, 270);
                Box edge = m.box(480, 270);
                yes(edge.x() + edge.w() <= 481 && edge.y() + edge.h() <= 271, m.feature().id + " ist draußen: " + edge);
                m.resize(150);
                near(150, m.percent(), 0.01);
            }
            for (Feature f : Features.all()) f.reset();
        });
        test("Größer gestellt bleibt jeder Teil des Spiels an seinem Rand", () -> {
            start();
            int w = 480;
            int h = 270;
            float[][] fixed = new float[3][];
            eu.darkbot.mod.hud.Part[] parts = {Features.TAB_LIST, Features.SCOREBOARD, Features.CHAT};
            for (int i = 0; i < 3; i++) fixed[i] = corner(parts[i].box(w, h), i);
            for (eu.darkbot.mod.hud.Part p : parts) p.resize(150);
            for (int i = 0; i < 3; i++) {
                float[] now = corner(parts[i].box(w, h), i);
                near(fixed[i][0], now[0], 0.01);
                near(fixed[i][1], now[1], 0.01);
            }
            // What is drawn must be where the frame says: the upper edge of the list, in the middle.
            Features.TAB_LIST.set(true);
            PaintCanvas c = new PaintCanvas(w, h, 1);
            yes(Features.TAB_LIST.begin(c), "wird gezeichnet");
            c.fill(w / 2f - 110, 9, 220, 80, 0xFFFFFFFF);
            Features.TAB_LIST.end(c);
            Box list = Features.TAB_LIST.box(w, h);
            near(list.x(), c.touched[0], 0.01);
            near(list.y(), c.touched[1], 0.01);
            near(list.x() + list.w(), c.touched[2], 0.01);
            for (Feature f : Features.all()) f.reset();
        });
        test("Was niemand verschoben hat, liegt nie übereinander", () -> {
            FakeGame g = start();
            g.armor = g.sampleArmor();
            g.effects = g.sampleEffects();
            for (HudElement e : Elements.all()) e.set(true);
            for (int[] s : new int[][] {{640, 360}, {480, 270}, {427, 240}, {960, 540}}) {
                Elements.paint(new PaintCanvas(s[0], s[1], 1), true);
                for (HudElement a : Elements.all()) {
                    for (HudElement b : Elements.all()) {
                        Box one = a.box(s[0], s[1]);
                        Box two = b.box(s[0], s[1]);
                        if (a == b || one == null || two == null) continue;
                        boolean apart = one.x() + one.w() <= two.x() || two.x() + two.w() <= one.x() || one.y() + one.h() <= two.y() || two.y() + two.h() <= one.y();
                        yes(apart, a.id + " liegt auf " + b.id + " bei " + s[0] + "x" + s[1] + ": " + one + " " + two);
                    }
                }
            }
            // Dragged away: the next one moves up, and nobody comes to lie on it.
            Elements.PING.moveTo(0, 15, 640, 360);
            Elements.paint(new PaintCanvas(640, 360, 1), true);
            yes(Elements.PING.moved() && Elements.CPS.box(640, 360).y() >= Elements.PING.box(640, 360).y() + Elements.PING.box(640, 360).h(), "die nächste weicht aus");
            for (Feature f : Features.all()) f.reset();
            yes(!Elements.PING.moved(), "wieder an ihrem Platz");
        });
        test("Geht eine Funktion schief, ruht nur sie", () -> {
            FakeGame g = start();
            Elements.TPS.set(true);
            g.broken = true;
            PaintCanvas c = new PaintCanvas(480, 270, 1);
            Core.frame(c);
            yes(c.clean(), "nichts bleibt offen");
            yes(Elements.FPS.faulty() && !Elements.FPS.on() && Elements.FPS.chosen(), "ruht, bleibt aber gewählt");
            yes(!Elements.TPS.faulty() && c.texts > 0, "der Rest geht weiter");
            g.broken = false;
            Core.frame(new PaintCanvas(480, 270, 1));
            yes(Elements.FPS.faulty(), "sie versucht es nicht von selbst wieder");
            Elements.FPS.set(true);
            yes(Elements.FPS.on(), "wieder eingeschaltet geht sie neu");
            yes(Core.guard(Features.ZOOM, () -> { throw new IllegalStateException("Probe"); }, 7) == 7 && Features.ZOOM.faulty(), "auch bei Fragen");
            for (Feature f : Features.all()) f.reset();
            yes(!Features.ZOOM.faulty(), "auf Standard gestellt");
        });
        test("Tasten heißen, wie es darauf steht", () -> {
            start();
            Texts.german(true);
            same("Shift rechts", Keys.name(Keys.RIGHT_SHIFT, null));
            same("Maus 4", Keys.name(Keys.MOUSE + 3, null));
            Texts.german(false);
            same("Right Shift", Keys.name(Keys.RIGHT_SHIFT, null));
            same("Mouse 4", Keys.name(Keys.MOUSE + 3, null));
            same("Esc", Keys.name(Keys.ESCAPE, null));
            Texts.german(true);
        });
        test("Alles aus heißt alles aus", () -> {
            FakeGame g = start();
            for (HudElement e : Elements.all()) e.set(true);
            PaintCanvas all = new PaintCanvas(480, 270, 1);
            Core.frame(all);
            yes(all.texts > 10, "vorher ist viel zu sehen: " + all.texts);
            Core.config().on(false);
            PaintCanvas c = new PaintCanvas(480, 270, 1);
            Core.frame(c);
            same(0, c.texts);
            yes(!Features.ZOOM.on() && !Features.ZOOM.scrolled(1), "auch der Zoom");
            Core.config().on(true);
            for (Feature f : Features.all()) f.reset();
        });
        test("Was die Fassung nicht hat, ist nicht da", () -> {
            FakeGame g = new FakeGame(folder);
            Core.start(g, Set.of("zoom"), Map.of(), line -> {});
            yes(Features.ZOOM.ready() && Features.ZOOM.on(), "Zoom");
            yes(!Features.WAYPOINTS.ready() && !Features.WAYPOINTS.on(), "Wegpunkte");
            yes(Elements.all().get(0).ready(), "Anzeigen immer");
        });
    }

    private static void keys() {
        test("Zoom: halten, Mausrad, weich zurück", () -> {
            start();
            yes(Core.key('C', true), "genommen");
            yes(Features.ZOOM.held(), "gehalten");
            for (int i = 0; i < 100; i++) Features.ZOOM.step(0.016);
            near(4, Features.ZOOM.now(), 0.01);
            yes(Features.ZOOM.scrolled(1), "Rad");
            for (int i = 0; i < 100; i++) Features.ZOOM.step(0.016);
            near(4.8, Features.ZOOM.now(), 0.01);
            for (int i = 0; i < 60; i++) Features.ZOOM.scrolled(-1);
            for (int i = 0; i < 200; i++) Features.ZOOM.step(0.016);
            yes(Features.ZOOM.now() >= 1, "nie weiter weg als sonst");
            Core.key('C', false);
            yes(!Features.ZOOM.scrolled(1), "ohne Taste gehört das Rad dem Spiel");
            for (int i = 0; i < 100; i++) Features.ZOOM.step(0.016);
            same(1.0, Features.ZOOM.now());
        });
        test("Zeichen am Namen: Bild und Schalter", () -> {
            start();
            yes(Features.BADGE.on() && Features.BADGE.tag.get() && Features.BADGE.list.get(), "von Anfang an dabei");
            int[] dots = eu.darkbot.mod.ui.Badge.PICTURE.argb();
            same(13 * 9, dots.length);
            same(0, dots[0]);
            same(0xFF0B0305, dots[9]);
            same(0xFFFFC8CE, dots[13 + 10]);
            int seen = 0;
            for (int d : dots) if (d != 0) seen++;
            same(64, seen);
            int[] again = new int[dots.length];
            for (var bar : eu.darkbot.mod.ui.Badge.BARS) {
                for (int x = bar.x(); x < bar.x() + bar.width(); x++) again[bar.y() * 13 + x] = bar.argb();
            }
            yes(java.util.Arrays.equals(dots, again), "die Streifen ergeben dasselbe Bild");
        });
        test("Weiche Bewegungen: Fenster und Spielerliste", () -> {
            start();
            Features.Smooth s = Features.SMOOTH;
            long[] now = {5_000_000_000L};
            yes(s.ready() && s.on(), "von Anfang an dabei");
            float before = s.window(now[0]);
            yes(before < 0.01f, "fängt zu an");
            for (int i = 0; i < 20; i++) {
                s.drawn();
                now[0] += 10_000_000;
                float open = s.window(now[0]);
                yes(open >= before && open <= 1, "geht nur auf");
                before = open;
            }
            same(1f, before);
            // Ein Ruckler, oder gleich das nächste Fenster: kein neues Öffnen.
            s.drawn();
            now[0] += 2_000_000_000L;
            same(1f, s.window(now[0]));
            for (int i = 0; i < 5; i++) s.drawn();
            now[0] += 100_000_000;
            same(1f, s.window(now[0]));
            for (int i = 0; i < 50; i++) s.drawn();
            now[0] += 800_000_000;
            yes(s.window(now[0]) < 0.01f, "das nächste öffnet sich wieder");
            yes(s.list(now[0]) < 0.01f, "die Liste auch");
            // Auch mit zwei Bildern in der Sekunde kommt sie an.
            s.drawn();
            now[0] += 500_000_000;
            same(1f, s.list(now[0]));
            for (int i = 0; i < 50; i++) s.drawn();
            now[0] += 800_000_000;
            s.windows.set(false);
            s.list.set(false);
            same(1f, s.window(now[0]));
            same(1f, s.list(now[0]));
            s.reset();
        });
        test("Weiche Bewegungen: Schnellleiste und Chat", () -> {
            start();
            Features.Smooth s = Features.SMOOTH;
            long now = 5_000_000_000L;
            same(100, s.place(100, now));
            int before = 100;
            for (int i = 0; i < 60; i++) {
                now += 10_000_000;
                int at = s.place(180, now);
                yes(at >= before && at <= 180 && (i > 0 || at < 180), "gleitet hin: " + at);
                before = at;
            }
            same(180, before);
            now += 1_000_000_000;
            same(20, s.place(20, now));
            same(0f, s.chat(now));
            s.said(9, now);
            near(9, s.chat(now), 0.001);
            yes(s.chat(now + 50_000_000) < 9 && s.chat(now + 50_000_000) > 0, "kommt hoch");
            same(0f, s.chat(now + 1_000_000_000));
            for (int i = 0; i < 100; i++) s.said(9, now);
            near(27, s.chat(now), 0.001);
            s.set(false);
            same(0f, s.chat(now));
            same(77, s.place(77, now));
            s.reset();
        });
        test("Freies Umsehen stellt die Kamera danach zurück", () -> {
            FakeGame g = start();
            Core.key(Keys.LEFT_ALT, true);
            same(1, g.camera);
            Features.FREELOOK.turn(90, 200);
            near(124, Features.FREELOOK.yaw(), 0.01);
            same(90f, Features.FREELOOK.pitch());
            Core.key(Keys.LEFT_ALT, false);
            same(0, g.camera);
            Core.key(Keys.LEFT_ALT, true);
            same(1, g.camera);
            g.windowOpen = true;
            Core.tick();
            same(0, g.camera);
        });
        test("Dauersprint und Schleichen auf Druck", () -> {
            FakeGame g = start();
            Features.SPRINT.set(true);
            Features.SPRINT.sneak.set(true);
            Core.tick();
            same(true, g.held.get(Game.Move.SPRINT));
            yes(Core.key(Keys.LEFT_SHIFT, true), "genommen");
            Core.key(Keys.LEFT_SHIFT, false);
            Core.tick();
            same(true, g.held.get(Game.Move.SNEAK));
            Core.key(Keys.LEFT_SHIFT, true);
            Core.key(Keys.LEFT_SHIFT, false);
            same(false, g.held.get(Game.Move.SNEAK));
            Core.key(Keys.LEFT_SHIFT, true);
            Core.tick();
            g.windowOpen = true;
            Core.tick();
            g.windowOpen = false;
            g.held.clear();
            Core.tick();
            same(true, g.held.get(Game.Move.SNEAK));
            Features.SPRINT.set(false);
            Core.tick();
            same(false, g.held.get(Game.Move.SNEAK));
            same(false, g.held.get(Game.Move.SPRINT));
            g.held.clear();
            Core.tick();
            yes(g.held.isEmpty(), "danach gehören die Tasten wieder dem Spiel");
            Features.SPRINT.reset();
        });
        test("Kurztexte schreiben genau einmal", () -> {
            FakeGame g = start();
            Features.AUTO_TEXT.set(true);
            Features.AUTO_TEXT.keys.get(1).set((int) 'G');
            yes(!Core.key('G', true), "ohne Text gehört die Taste dem Spiel");
            Features.AUTO_TEXT.texts.get(1).set(" /home ");
            Core.key('G', true);
            Core.key('G', false);
            same(List.of("/home"), g.said);
            Features.AUTO_TEXT.reset();
        });
        test("Im Chat und in Fenstern bekommt das Spiel alle Tasten", () -> {
            FakeGame g = start();
            g.windowOpen = true;
            yes(!Core.key('C', true) && !Core.key(Keys.RIGHT_SHIFT, true) && !Core.key('B', true), "nichts genommen");
            same(null, g.view);
            g.windowOpen = false;
            yes(Core.key(Keys.RIGHT_SHIFT, true), "Menü");
            yes(g.view instanceof Editor, "offen");
            g.show(null);
        });
    }

    private static void comfort() {
        test("Gesperrte Plätze: merken, wieder freigeben, Neustart", () -> {
            FakeGame g = start();
            Features.SLOT_LOCK.toggle(8);
            yes(!Features.SLOT_LOCK.holds(8), "ausgeschaltet sperrt nichts");
            Features.SLOT_LOCK.set(true);
            Features.SLOT_LOCK.toggle(39);
            Core.save();
            Core.start(g, EVERYTHING, Map.of(), line -> {});
            yes(Features.SLOT_LOCK.holds(8) && Features.SLOT_LOCK.holds(39) && !Features.SLOT_LOCK.holds(3) && !Features.SLOT_LOCK.holds(-1), "gemerkt");
            Features.SLOT_LOCK.toggle(8);
            yes(!Features.SLOT_LOCK.holds(8) && Features.SLOT_LOCK.holds(39), "wieder frei");
            same(1, Features.SLOT_LOCK.shown().size());
        });
        test("Streamer: eigener Name, andere und die Adresse", () -> {
            FakeGame g = start();
            g.server = "play.example.org:25566";
            String line = "Beispiel und Maximilian auf play.example.org:25566";
            same(line, Features.STREAMER.hides(g).clean(line));
            Features.STREAMER.set(true);
            same("Streamer und Maximilian auf •••", Features.STREAMER.hides(g).clean(line));
            Features.STREAMER.others.set(true);
            Features.STREAMER.address.set(false);
            same("Streamer und Spieler 1 auf play.example.org:25566", Features.STREAMER.hides(g).clean(line));
            yes(Features.STREAMER.hides(g).same(Features.STREAMER.hides(g)), "gleich bleibt gleich");
            g.players = List.of("Anna");
            same("Maximilian, Spieler 1", Features.STREAMER.hides(g).clean("Maximilian, Anna"));
        });
        test("Streamer: jede Schreibweise der Adresse, und nur sie", () -> {
            Hidden h = new Hidden(List.of(Hidden.address("Play.Example.net:25570"), Hidden.name("DarkMax", "DarkMaxLive"), Hidden.name("Max", "Spieler 1")));
            same("•••", h.clean("play.example.net"));
            same("Kauf auf •••/shop", h.clean("Kauf auf store.EXAMPLE.NET/shop"));
            same("» ••• «", h.clean("» ᴇxᴀᴍᴘʟᴇ.ɴᴇᴛ «"));
            same("www •••: los", h.clean("www example.net: los"));
            same("notexample.net", h.clean("notexample.net"));
            same("DarkMaxLive", h.clean("darkmax"));
            same("DarkMaxLive und DarkMaxLive", h.clean("DarkMaxLive und DarkMax"));
            same("Maximum, Spieler 1, [Spieler 1]", h.clean("Maximum, MAX, [max]"));
            same(List.of(new Hidden.Span(1, 4, "Spieler 1")), h.in(" Max "));
            same("•••", new Hidden(List.of(Hidden.address("play.example.co.uk"))).clean("example.co.uk"));
            same("•••, 10.0.0.1", new Hidden(List.of(Hidden.address("192.0.2.17"))).clean("192.0.2.17:25565, 10.0.0.1"));
            yes(Hidden.address("localhost:25565") == null, "kein Geheimnis");
same("•••:25565", new Hidden(List.of(Hidden.address("[2001:db8::1]:25565"))).clean("[2001:db8::1]:25565"));
            same("zu ••• los", new Hidden(List.of(Hidden.address("wohnzimmer"))).clean("zu Wohnzimmer los"));
        });
        test("Streamer: im Menü stehen keine Koordinaten", () -> {
            FakeGame g = start();
            Core.waypoints().add(g, "Basis", 1234, 70, -5678);
            Menu menu = new Menu(Menu.Tab.POINTS);
            Ui ui = new Ui(g);
            yes(draw(menu, ui, 640, 360, 0, 0).written.stream().anyMatch(t -> t.contains("1234")), "sonst schon");
            Features.STREAMER.set(true);
            PaintCanvas c = draw(menu, ui, 640, 360, 0, 0);
            yes(c.written.stream().noneMatch(t -> t.contains("1234") || t.contains("5678")), "versteckt");
            yes(c.written.stream().anyMatch(t -> t.contains("Basis")), "der Name bleibt");
        });
        test("Eine Datei, die gerade niemand lesen darf, wird nicht überschrieben", () -> {
            Path file = folder.resolve("voll.json");
            java.nio.file.Files.createDirectory(file);
            java.nio.file.Files.writeString(file.resolve("x"), "bleibt");
            yes(Files.read(file) == null, "nichts zu lesen");
            Files.write(file, new JsonObject());
            yes(java.nio.file.Files.isDirectory(file), "unberührt");
            yes(!java.nio.file.Files.exists(folder.resolve("voll.json.kaputt")), "nicht beiseite gelegt");
            Path shut = folder.resolve("zu.json");
            java.nio.file.Files.writeString(shut, "{\"a\":1}");
            if (shut.toFile().setReadable(false) && !java.nio.file.Files.isReadable(shut)) {
                yes(Files.read(shut) == null, "nicht lesbar");
                Files.write(shut, new JsonObject());
                shut.toFile().setReadable(true);
                same("{\"a\":1}", java.nio.file.Files.readString(shut));
            }
            same(1, Files.read(shut).get("a").getAsInt());
            Files.write(shut, new JsonObject());
            same(0, Files.read(shut).size());
        });
        test("Wegpunkte eines Realms bleiben bei ihm, auch mit neuer Adresse", () -> {
            FakeGame g = start();
            g.realm = "12";
            g.server = "198.51.100.1:1000";
            Core.waypoints().add(g, "Burg", 1, 2, 3);
            g.server = "198.51.100.9:2000";
            same(1, Core.waypoints().ofWorld(g).size());
            g.realm = "13";
            same(0, Core.waypoints().ofWorld(g).size());
        });
        test("Neu verbinden: nur nach einem Abbruch, nur ein paar Mal", () -> {
            start();
            Reconnect r = new Reconnect();
            r.lost("multiplayer.disconnect.banned", 1000);
            same(-1, r.left(1000));
            r.lost(null, 1000);
            yes(!r.due(99_999_999), "ein eigener Text des Servers wartet auf einen Klick");
            r.lost("disconnect.timeout", 1000);
            same(8, r.left(1000));
            same(1, r.left(8999));
            yes(!r.due(8999) && r.due(9000) && !r.due(9001), "genau einmal");
            for (int i = 1; i < Reconnect.TRIES; i++) {
                r.lost("disconnect.timeout", 0);
                yes(r.due(8000), "noch ein Versuch");
            }
            r.lost("disconnect.timeout", 0);
            same(-1, r.left(0));
            r.playing();
            r.lost("disconnect.timeout", 0);
            same(8, r.left(0));
            r.stop();
            yes(!r.due(99_999), "Fenster zu");
        });
        test("Tipps wechseln erst beim nächsten Laden", () -> {
            start();
            String one = Tips.line(100_000);
            same(one, Tips.line(100_016));
            String next = Tips.line(200_000);
            yes(!next.equals(one), "ein anderer");
            for (int i = 0; i < 200; i++) yes(!Tips.line(300_000 + i * 5000L).contains("{"), "ohne Lücke");
        });
        test("Spieler-Menü: schreiben, kopieren, stummschalten", () -> {
            FakeGame g = start();
            g.view = new eu.darkbot.mod.ui.PlayerMenu("Maximilian", "0c");
            Ui ui = new Ui(g);
            yes(find(ui, g.view, g, 320, 240, () -> g.muted.contains("0c")) != null, "stumm");
            yes(g.said.contains("… /msg Maximilian "), "schreiben");
            draw(new eu.darkbot.mod.ui.PlayerMenu("Maximilian", null), ui, 320, 240, 0, 0);
        });
    }

    private static String cape(String id) {
        return "{\"id\":\"" + id + "\",\"name\":\"Cape " + id + "\",\"file\":\"" + id + ".png\"}";
    }

    /** Plays the launcher: answers every line it gets. */
    private static ServerSocket fakeLauncher(String key, List<String> got) throws IOException {
        ServerSocket server = new ServerSocket(0, 1, InetAddress.getLoopbackAddress());
        Thread t = new Thread(() -> {
            try (Socket s = server.accept()) {
                BufferedReader in = new BufferedReader(new InputStreamReader(s.getInputStream(), StandardCharsets.UTF_8));
                for (String line = in.readLine(); line != null; line = in.readLine()) {
                    got.add(line);
                    JsonObject o = JsonParser.parseString(line).getAsJsonObject();
                    int id = o.get("id").getAsInt();
                    String accounts = "\"accounts\":[{\"id\":\"1\",\"name\":\"Eins\",\"uuid\":\"0a\",\"active\":true},{\"id\":\"2\",\"name\":\"Zwei\",\"uuid\":\"0b\",\"active\":false}]";
                    String answer = switch (o.get("ask").getAsString()) {
                        case "hello" -> o.get("key").getAsString().equals(key) ? "\"ok\":{" + accounts + "}" : "\"error\":{\"code\":\"KEY\",\"text\":\"nein\"}";
                        case "accounts" -> "\"ok\":{" + accounts + "}";
                        case "capes" -> "\"ok\":{\"capes\":[" + cape("a") + "," + cape("b") + "]}";
                        case "cape" -> {
                            String wanted = o.get("cape").getAsString();
                            s.getOutputStream().write(("{\"tell\":\"cape\",\"cape\":" + (wanted.isEmpty() ? "null" : cape(wanted)) + "}\n").getBytes(StandardCharsets.UTF_8));
                            yield "\"ok\":{}";
                        }
                        case "session" -> o.get("account").getAsString().equals("2")
                            ? "\"ok\":{\"name\":\"Zwei\",\"uuid\":\"0b\",\"token\":\"geheim\"}"
                            : "\"error\":{\"code\":\"LOGIN_NEEDED\",\"text\":\"Neu anmelden\"}";
                        default -> "\"ok\":{}";
                    };
                    // Lines that make no sense in between must not disturb anything.
                    s.getOutputStream().write(("Unsinn\n{\"id\":99999,\"ok\":{}}\n{\"id\":" + id + "," + answer + "}\n").getBytes(StandardCharsets.UTF_8));
                }
            } catch (IOException e) {
                // The other side is gone: the test is over.
            }
        });
        t.setDaemon(true);
        t.start();
        return server;
    }

    private static void link() {
        test("Verbindung zum Launcher: Konten, Wechsel, Absage", () -> {
            List<String> got = new ArrayList<>();
            List<String> log = new ArrayList<>();
            try (ServerSocket server = fakeLauncher("abcdefghijklmnop1234", got)) {
                Launcher l = Launcher.connect(Map.of(Launcher.VARIABLE, server.getLocalPort() + ":abcdefghijklmnop1234"), "26.4.1", log::add);
                for (int i = 0; i < 200 && l.accounts().isEmpty(); i++) Thread.sleep(10);
                same(2, l.accounts().size());
                yes(l.there(), "da");
                same("Zwei", l.refresh().get(5, TimeUnit.SECONDS).get(1).name());
                Launcher.Session s = l.session("2").get(5, TimeUnit.SECONDS);
                same("geheim", s.token());
                yes(!s.toString().contains("geheim"), "der Schlüssel steht nie in einem Text");
                try {
                    l.session("1").join();
                    yes(false, "hätte abgelehnt werden müssen");
                } catch (CompletionException e) {
                    same("LOGIN_NEEDED", ((Launcher.Refused) e.getCause()).code);
                }
                yes(log.stream().noneMatch(line -> line.contains("geheim") || line.contains("abcdefghijklmnop1234")), "nichts davon im Protokoll");
            }
        });
        test("Eigene Capes: Liste, anlegen, ablegen; der Launcher sagt Bescheid", () -> {
            try (ServerSocket server = fakeLauncher("abcdefghijklmnop1234", new ArrayList<>())) {
                Launcher l = Launcher.connect(Map.of(Launcher.VARIABLE, server.getLocalPort() + ":abcdefghijklmnop1234"), "26.4.1", line -> {});
                for (int i = 0; i < 200 && l.accounts().isEmpty(); i++) Thread.sleep(10);
                yes(l.cape() == null, "am Anfang keins");
                same("Cape b", l.capes().get(5, TimeUnit.SECONDS).get(1).name());
                l.wear("b").get(5, TimeUnit.SECONDS);
                same("b.png", l.cape().file());
                l.refresh().get(5, TimeUnit.SECONDS);
                same("b", l.cape().id());
                l.wear(null).get(5, TimeUnit.SECONDS);
                yes(l.cape() == null, "wieder keins");
            }
        });
        test("Ohne Launcher gibt es keine Konten, und nichts wartet ewig", () -> {
            for (String bad : new String[] {"", "x", "80", "99999:abcdefghijklmnop1234", "80:kurz", "80:abcdefghijklmnop 1234"}) {
                yes(Launcher.connect(Map.of(Launcher.VARIABLE, bad), "1", line -> {}) == Launcher.NONE, bad);
            }
            yes(Launcher.connect(Map.of(), "1", line -> {}) == Launcher.NONE, "keine Angabe");
            try {
                Launcher.NONE.refresh().join();
                yes(false, "hätte scheitern müssen");
            } catch (CompletionException e) {
                same("GONE", ((Launcher.Refused) e.getCause()).code);
            }
        });
    }

    private static void games() {
        test("Kleine Spiele halten ihre Regeln ein", eu.darkbot.mod.games.GameTests::all);
    }

    /** Draws a view and answers the toolkit, so clicks can follow. */
    static PaintCanvas draw(View v, Ui ui, int w, int h, double mx, double my) {
        PaintCanvas c = new PaintCanvas(w, h, 1);
        v.behind(c);
        ui.begin(c, Core.theme(), mx, my);
        v.draw(ui);
        ui.end();
        yes(c.clean(), "etwas blieb offen");
        yes(c.touched[0] >= -0.51 && c.touched[1] >= -0.51 && c.touched[2] <= w + 0.51 && c.touched[3] <= h + 0.51, "ragt aus dem Fenster " + w + "x" + h + ": " + java.util.Arrays.toString(c.touched) + " " + v.getClass().getSimpleName());
        return c;
    }

    private static final int[][] SIZES = {{480, 270}, {427, 240}, {640, 360}, {960, 540}, {320, 240}, {1920, 1080}};

    /** Says which page it was. */
    private static void page(String name, Runnable draws) {
        try {
            draws.run();
        } catch (AssertionError e) {
            throw new AssertionError(name + ": " + e.getMessage(), e);
        }
    }

    private static void windows() {
        test("Jede Seite des Menüs passt in jedes Fenster", () -> {
            FakeGame g = start();
            Core.waypoints().add(g, "Ein ziemlich langer Name für ein Haus", -29_999_984, 319, 29_999_984);
            Core.config().add("Zweite Vorlage mit Namen");
            for (int[] s : SIZES) {
                for (Menu.Tab tab : Menu.Tab.values()) page("Reiter " + tab, () -> draw(new Menu(tab), new Ui(g), s[0], s[1], s[0] / 2.0, s[1] / 2.0));
                draw(new Editor(), new Ui(g), s[0], s[1], 5, 5);
                for (Feature f : Features.all()) page("Einstellungen " + f.id, () -> draw(new Menu(f), new Ui(g), s[0], s[1], 100, 100));
            }
            for (boolean light : new boolean[] {true, false}) {
                Core.config().light(light);
                draw(new Menu(Menu.Tab.MODS), new Ui(g), 480, 270, 10, 10);
            }
        });
        test("Ein Klick auf eine Karte schaltet, ein Rechtsklick stellt ein", () -> {
            FakeGame g = start();
            Menu m = new Menu(Menu.Tab.MODS);
            Ui ui = new Ui(g);
            draw(m, ui, 640, 360, 0, 0);
            Feature first = Features.all().get(0);
            boolean before = first.chosen();
            float[] at = find(ui, m, g, 640, 360, () -> first.chosen() != before);
            yes(at != null, "keine Karte gefunden");
            first.set(before);
        });
        test("Die Suche im Menü findet, was man schreibt", () -> {
            FakeGame g = start();
            Menu m = new Menu(Menu.Tab.MODS);
            Ui ui = new Ui(g);
            draw(m, ui, 640, 360, 360, 72);
            ui.moved(360, 72);
            yes(ui.pressed(0), "in das Feld geklickt");
            ui.released();
            draw(m, ui, 640, 360, 360, 72);
            yes(ui.writing(), "schreibt");
            for (String letter : "zoom".split("")) ui.typed(letter);
            draw(m, ui, 640, 360, 360, 72);
            boolean before = Features.ZOOM.chosen();
            draw(m, ui, 640, 360, 200, 100);
            ui.pressed(0);
            yes(Features.ZOOM.chosen() != before, "die erste Karte ist der Zoom");
            Features.ZOOM.set(before);
        });
        test("Schreiben, Einfügen, Löschen in einem Feld", () -> {
            FakeGame g = start();
            Ui ui = new Ui(g);
            StringBuilder text = new StringBuilder();
            boolean[] done = {false};
            Runnable once = () -> {
                PaintCanvas c = new PaintCanvas(480, 270, 1);
                ui.begin(c, Theme.DARK, 20, 20);
                ui.field("f", text.toString(), "leer", 6, 10, 10, 100, s -> {
                    text.setLength(0);
                    text.append(s);
                }, () -> done[0] = true);
                ui.end();
            };
            once.run();
            yes(!ui.writing() && !ui.typed("a"), "noch nicht gewählt");
            ui.moved(20, 20);
            yes(ui.pressed(0), "angeklickt");
            once.run();
            yes(ui.writing(), "schreibt");
            ui.typed("ab\n\u00a7c");
            same("abc", text.toString());
            once.run();
            g.copied = "defghij";
            ui.key('V', true);
            same("abcdef", text.toString());
            once.run();
            ui.key(Keys.BACKSPACE, false);
            same("abcde", text.toString());
            once.run();
            ui.key(Keys.ENTER, false);
            yes(done[0] && !ui.writing(), "fertig");
        });
        test("Auf eine Taste warten; Esc heißt keine", () -> {
            Ui ui = new Ui(start());
            int[] got = {-1};
            ui.waitForKey("k", c -> got[0] = c);
            yes(ui.waitsFor("k") && ui.key('H', false), "nimmt sie");
            same((int) 'H', got[0]);
            ui.waitForKey("k", c -> got[0] = c);
            ui.key(Keys.ESCAPE, false);
            same(Keys.NONE, got[0]);
            ui.waitForKey("k", c -> got[0] = c);
            ui.pressed(1);
            same(Keys.MOUSE + 1, got[0]);
        });
        test("Im Editor: ziehen, größer, einstellen, wegnehmen", () -> {
            FakeGame g = start();
            HudElement fps = Elements.all().get(0);
            for (HudElement e : Elements.all()) e.set(false);
            fps.reset();
            fps.set(true);
            Editor editor = new Editor();
            g.view = editor;
            Ui ui = new Ui(g);
            draw(editor, ui, 480, 270, 0, 0);
            Box b = fps.box(480, 270);
            double mx = b.x() + b.w() / 2;
            double my = b.y() + b.h() / 2;
            draw(editor, ui, 480, 270, mx, my);
            ui.pressed(0);
            ui.moved(mx + 100, my + 100);
            Box moved = fps.box(480, 270);
            near(b.x() + 100, moved.x(), 1);
            near(b.y() + 100, moved.y(), 1);
            ui.released();
            draw(editor, ui, 480, 270, mx + 100, my + 100);
            yes(editor.scrolled(ui, 1), "Rad");
            near(110, fps.percent(), 0.01);
            ui.pressed(1);
            yes(g.view instanceof Menu, "Rechtsklick öffnet die Einstellungen");
            yes(!Editor.isOpen(), "der Editor ist zu");
            g.show(null);
            for (Feature f : Features.all()) f.reset();
        });
    }

    /** Tries places in a grid until `done` says yes. */
    private static float[] find(Ui ui, View v, FakeGame g, int w, int h, java.util.function.BooleanSupplier done) {
        // Above are the tabs: a click there would lead somewhere else.
        for (int y = h / 4 + 4; y < h - 10; y += 12) {
            for (int x = w / 4; x < w - 20; x += 20) {
                draw(v, ui, w, h, x, y);
                ui.pressed(0);
                ui.released();
                if (done.getAsBoolean()) return new float[] {x, y};
            }
        }
        return null;
    }
}
