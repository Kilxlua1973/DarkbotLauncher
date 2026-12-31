package eu.darkbot.mod;

import eu.darkbot.mod.hud.Elements;
import eu.darkbot.mod.hud.HudElement;
import eu.darkbot.mod.ui.Editor;
import eu.darkbot.mod.ui.Menu;
import eu.darkbot.mod.ui.Ui;
import eu.darkbot.mod.ui.View;
import java.nio.file.Path;
import java.util.Map;

/** Pictures of our windows, to look at. */
final class Look {
    private Look() {}

    private static void one(Path to, String name, View v, FakeGame g, int w, int h, int pixels, double mx, double my) throws Exception {
        PaintCanvas c = new PaintCanvas(w, h, pixels);
        c.world();
        Ui ui = new Ui(g);
        for (int i = 0; i < 2; i++) {
            if (i == 1) c.world();
            v.behind(c);
            ui.begin(c, Core.theme(), mx, my);
            v.draw(ui);
            ui.end();
        }
        c.save(to.resolve(name + ".png"));
    }

    static void paint(Path to) throws Exception {
        java.nio.file.Files.createDirectories(to);
        Path folder = java.nio.file.Files.createTempDirectory("darkbot-bilder");
        FakeGame g = new FakeGame(folder);
        Core.start(g, AllTests.EVERYTHING, Map.of(), System.out::println);
        g.armor = g.sampleArmor();
        g.effects = g.sampleEffects();
        g.held.put(Game.Move.FORWARD, true);
        Core.waypoints().add(g, "Haus", 200, 64, -300);
        Core.waypoints().add(g, "Mine", -40, 12, -500);
        PaintCanvas hud = new PaintCanvas(480, 270, 3);
        hud.world();
        Core.frame(hud);
        hud.save(to.resolve("1-standard.png"));
        for (HudElement e : Elements.all()) e.set(true);
        Features.CROSSHAIR.set(true);
        hud.world();
        Core.frame(hud);
        hud.save(to.resolve("2-alle-anzeigen.png"));
        one(to, "3-editor", new Editor(), g, 480, 270, 3, 12, 12);
        new Editor().closed();
        one(to, "4-menue", new Menu(Menu.Tab.MODS), g, 480, 270, 3, 230, 90);
        one(to, "5-einstellen", new Menu(Features.CROSSHAIR), g, 480, 270, 3, 0, 0);
        one(to, "6-vorlagen", new Menu(Menu.Tab.SETS), g, 480, 270, 3, 0, 0);
        one(to, "7-wegpunkte", new Menu(Menu.Tab.POINTS), g, 480, 270, 3, 0, 0);
        one(to, "8-spiele", new Menu(Menu.Tab.GAMES), g, 480, 270, 3, 0, 0);
        one(to, "9-klein", new Menu(Menu.Tab.MODS), g, 427, 240, 2, 0, 0);
        Core.config().light(true);
        one(to, "10-hell", new Menu(Menu.Tab.MODS), g, 480, 270, 3, 0, 0);
        Core.config().light(false);
        for (Feature f : Features.all()) f.reset();
    }
}
