package eu.darkbot.mod.hud;

import eu.darkbot.mod.Game;
import eu.darkbot.mod.Setting;
import eu.darkbot.mod.ui.Canvas;
import java.util.List;

/** Potion effects with their name and the time that is left. */
public final class Effects extends HudElement {
    private static final String[] LEVELS = {"", " II", " III", " IV", " V", " VI", " VII", " VIII", " IX", " X"};

    public final Setting.Toggle names = toggle("names", true);
    private List<Game.Effect> effects = List.of();

    Effects() {
        super("effects", false, Places.Spot.RIGHT);
    }

    static String name(Game.Effect e) {
        return e.name() + (e.level() >= 1 && e.level() <= LEVELS.length ? LEVELS[e.level() - 1] : " " + e.level());
    }

    static String left(Game.Effect e) {
        return e.ticks() < 0 ? "∞" : Elements.time(e.ticks() / 20);
    }

    @Override
    protected void prepare(Canvas c, Game g, boolean example) {
        effects = g.effects();
        if (effects.isEmpty() && example) effects = g.sampleEffects();
        if (effects.isEmpty()) return;
        float words = 0;
        for (Game.Effect e : effects) words = Math.max(words, Math.max(names.get() ? c.textWidth(name(e)) : 0, c.textWidth(left(e))));
        w = 18 + 3 + words + 2 * PAD;
        h = effects.size() * 21 + 1;
    }

    @Override
    protected void paint(Canvas c) {
        for (int i = 0; i < effects.size(); i++) {
            Game.Effect e = effects.get(i);
            float y = 2 + i * 21;
            if (e.icon() != null) c.sprite(e.icon(), PAD, y, 18);
            float at = names.get() ? y + 10 : y + 5;
            if (names.get()) c.text(name(e), PAD + 21, y, e.good() ? colour.get() : 0xFFFF6B6B, shadow.get());
            // The last ten seconds stand out.
            boolean soon = e.ticks() >= 0 && e.ticks() < 200;
            c.text(left(e), PAD + 21, at, soon ? 0xFFFBBF24 : accent.get(), shadow.get());
        }
    }
}
