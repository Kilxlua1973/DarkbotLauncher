package eu.darkbot.mod.hud;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Game;
import eu.darkbot.mod.Setting;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.ui.Canvas;

/** The keys to walk with, the mouse buttons and the jump key; what is pressed lights up. */
public final class KeyStrokes extends HudElement {
    private static final int KEY = 18;
    private static final int GAP = 2;

    public final Setting.Toggle mouse = toggle("mouse", true);
    public final Setting.Toggle jump = toggle("jump", true);
    public final Setting.Colour down = colour("down", 0xC0FF2D46);
    private Game game;

    KeyStrokes() {
        // Every key has its own ground.
        super("keys", false, Places.Spot.CORNER, false);
    }

    @Override
    protected void prepare(Canvas c, Game g, boolean example) {
        game = g;
        w = 3 * KEY + 2 * GAP;
        h = 2 * KEY + GAP + (mouse.get() ? KEY + GAP : 0) + (jump.get() ? 10 + GAP : 0);
    }

    @Override
    protected void paint(Canvas c) {
        int step = KEY + GAP;
        key(c, "W", Game.Move.FORWARD, step, 0, KEY, KEY);
        key(c, "A", Game.Move.LEFT, 0, step, KEY, KEY);
        key(c, "S", Game.Move.BACK, step, step, KEY, KEY);
        key(c, "D", Game.Move.RIGHT, 2 * step, step, KEY, KEY);
        float y = 2 * step;
        if (mouse.get()) {
            float half = (w - GAP) / 2;
            long now = System.currentTimeMillis();
            key(c, button("keys.left", Core.tracker().clicks(true, now)), Game.Move.ATTACK, 0, y, half, KEY);
            key(c, button("keys.right", Core.tracker().clicks(false, now)), Game.Move.USE, half + GAP, y, half, KEY);
            y += step;
        }
        if (jump.get()) {
            key(c, "", Game.Move.JUMP, 0, y, w, 10);
            c.fill(w / 2 - 10, y + 4, 20, 2, colour.get());
        }
    }

    private static String button(String name, int clicks) {
        return clicks > 0 ? Integer.toString(clicks) : Texts.of(name);
    }

    private void key(Canvas c, String s, Game.Move move, float x, float y, float width, float height) {
        c.fill(x, y, width, height, game.pressed(move) ? down.get() : backColour.get());
        if (!s.isEmpty()) c.text(s, x + (width - c.textWidth(s)) / 2 + 0.5f, y + (height - 8) / 2, colour.get(), shadow.get());
    }
}
