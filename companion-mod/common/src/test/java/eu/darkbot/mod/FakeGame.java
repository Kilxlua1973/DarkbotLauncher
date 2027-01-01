package eu.darkbot.mod;

import eu.darkbot.mod.link.Launcher;
import eu.darkbot.mod.ui.View;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;

/** A game that only remembers what it was asked. */
public final class FakeGame implements Game {
    final Path folder;
    public boolean german = true;
    public boolean inWorld = true;
    public boolean broken;
    public boolean windowOpen;
    public View view;
    public String server = "play.example.org";
    public String world;
    public String realm;
    public String dimension = "minecraft:overworld";
    public double x = 128.4;
    public double y = 64;
    public double z = -312.7;
    public float yaw = 34;
    public int camera;
    public List<Gear> armor = List.of();
    public List<Effect> effects = List.of();
    public final Map<Move, Boolean> held = new EnumMap<>(Move.class);
    public final List<String> said = new ArrayList<>();
    public String copied = "";
    public String opened = "";
    public int shots;
    public Launcher.Session session;
    public String accountId = "00000000-0000-0000-0000-00000000000a";

    public FakeGame(Path folder) {
        this.folder = folder;
    }

    @Override public String version() { return "26.4.1"; }
    @Override public Path folder() { return folder; }
    @Override public boolean german() { return german; }
    @Override public boolean inWorld() { return inWorld; }
    @Override public boolean windowOpen() { return windowOpen || view != null; }
    @Override public int fps() {
        if (broken) throw new IllegalStateException("Probe");
        return 144;
    }
    @Override public int ping() { return server == null ? -1 : 23; }
    @Override public double x() { return x; }
    @Override public double y() { return y; }
    @Override public double z() { return z; }
    @Override public float yaw() { return yaw; }
    @Override public float pitch() { return 5; }
    @Override public long day() { return 12; }
    @Override public int dayTicks() { return 7300; }
    @Override public String biome() { return "Kirschblütenhain"; }
    @Override public String dimension() { return dimension; }
    @Override public int blockLight() { return 7; }
    @Override public int skyLight() { return 15; }
    @Override public float saturation() { return 4.6f; }
    @Override public List<Gear> armor() { return armor; }
    @Override public Gear mainHand() { return new Gear("stone", "Stein", 32, 96, 0, 0); }
    @Override public Gear offHand() { return null; }
    @Override public List<Effect> effects() { return effects; }

    @Override
    public List<Gear> sampleArmor() {
        return List.of(
            new Gear("helmet", "Diamanthelm", 1, 1, 340, 363),
            new Gear("chest", "Diamantbrustplatte", 1, 1, 300, 528),
            new Gear("legs", "Diamantbeinschutz", 1, 1, 120, 495),
            new Gear("boots", "Diamantstiefel", 1, 1, 30, 429));
    }

    @Override
    public List<Effect> sampleEffects() {
        return List.of(new Effect("speed", "Schnelligkeit", 2, 1500, true), new Effect("poison", "Vergiftung", 1, 140, false));
    }

    @Override public List<String> packs() { return List.of("Beispielpaket"); }
    @Override public float shieldWait() { return 0; }
    @Override public boolean pressed(Move move) { return held.getOrDefault(move, false); }
    @Override public void hold(Move move, boolean down) { held.put(move, down); }
    @Override public boolean isKey(Move move, int code) { return move == Move.SNEAK && code == Keys.LEFT_SHIFT; }
    @Override public int camera() { return camera; }
    @Override public void camera(int mode) { camera = mode; }
    @Override public double health() { return 20; }
    @Override public List<Label> labels() { return List.of(); }
    @Override public String server() { return server; }
    @Override public String world() { return world; }
    @Override public String realm() { return realm; }

    @Override
    public Spot spot(double sx, double sy, double sz) {
        return new Spot(200, 90, Math.sqrt((sx - x) * (sx - x) + (sy - y) * (sy - y) + (sz - z) * (sz - z)));
    }

    public List<String> players = List.of("Maximilian", "Max");
    public final java.util.Set<String> muted = new java.util.HashSet<>();

    @Override public List<String> players() { return players; }
    @Override public void write(String text) { said.add("… " + text); }

    @Override
    public eu.darkbot.mod.ui.Picture read(String file) {
        try {
            java.awt.image.BufferedImage image = javax.imageio.ImageIO.read(Path.of(file).toFile());
            if (image == null) return null;
            int w = image.getWidth();
            return new eu.darkbot.mod.ui.Picture(file, w, image.getHeight(), image.getRGB(0, 0, w, image.getHeight(), null, 0, w));
        } catch (java.io.IOException e) {
            return null;
        }
    }

    @Override public boolean muted(String uuid) { return muted.contains(uuid); }

    @Override
    public void mute(String uuid, boolean yes) {
        if (yes) muted.add(uuid);
        else muted.remove(uuid);
    }

    @Override public String letter(int code) { return code == 'Y' ? "Z" : code >= 'A' && code <= 'Z' ? String.valueOf((char) code) : null; }
    @Override public void say(String text) { said.add(text); }
    @Override public void message(String text) { said.add("! " + text); }

    @Override
    public void show(View next) {
        if (view != null) view.closed();
        view = next;
        if (next != null) Core.windowOpened();
    }

    @Override public void connect(String address) { said.add("> " + address); }
    @Override public String accountName() { return session == null ? "Beispiel" : session.name(); }
    @Override public String accountId() { return session == null ? accountId : session.uuid(); }

    @Override
    public CompletableFuture<Void> use(Launcher.Session next) {
        session = next;
        return CompletableFuture.completedFuture(null);
    }

    @Override public void copy(String text) { copied = text; }
    @Override public String pasted() { return copied; }
    @Override public void clickSound() {}
    @Override public void cleanShot() { shots++; }
    @Override public void openFolder(String name) { opened = name; }
}
