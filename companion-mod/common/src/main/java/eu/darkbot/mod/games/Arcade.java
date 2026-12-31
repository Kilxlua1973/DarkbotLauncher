package eu.darkbot.mod.games;

import eu.darkbot.mod.Texts;
import eu.darkbot.mod.ui.Theme;
import eu.darkbot.mod.ui.Ui;
import java.util.List;

/** Small games for the time in a queue. */
public final class Arcade {
    /** One small game. It draws itself into a square field. */
    interface Game {
        String id();

        void draw(Ui ui, float x, float y, float side);

        boolean key(int code);

        void restart();

        int points();

        boolean over();
    }

    private static final List<Game> ALL = List.of(new Snake(), new Merge(), new Mines());
    private static Game now = ALL.get(0);

    private Arcade() {}

    public static void draw(Ui ui, float x, float y, float w, float h) {
        Theme t = ui.theme();
        float side = Math.min(h, w - 120);
        float at = y;
        for (Game g : ALL) {
            Game one = g;
            ui.button(Texts.of("game." + g.id()), null, x, at, 108, 16, g == now, () -> now = one);
            at += 20;
        }
        at += 6;
        ui.text(Texts.of("game.points", now.points()), x, at, t.text());
        for (String line : ui.wrap(Texts.of("game." + now.id() + ".text"), 108, true)) {
            at += ui.smallLine() + 1;
            ui.small(line, x, at + 4, t.soft());
        }
        ui.button(Texts.of("game.again"), "refresh", x, y + h - 16, 108, 16, false, () -> now.restart());
        float gx = x + 120 + Math.max(0, (w - 120 - side) / 2);
        ui.panel(gx, y, side, side, t.panel(), t.line());
        now.draw(ui, gx + 2, y + 2, side - 4);
        if (now.over()) {
            ui.fill(gx, y + side / 2 - 14, side, 28, 0xD0000000);
            String s = Texts.of("game.over", now.points());
            ui.text(s, gx + (side - ui.textWidth(s)) / 2, y + side / 2 - 4, 0xFFFFFFFF);
        }
    }

    public static boolean key(int code) {
        return now.key(code);
    }
}
