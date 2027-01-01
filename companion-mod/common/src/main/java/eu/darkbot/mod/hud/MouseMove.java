package eu.darkbot.mod.hud;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Game;
import eu.darkbot.mod.ui.Canvas;

/** A small field with a dot that goes where the mouse goes. */
public final class MouseMove extends HudElement {
    private static final int SIDE = 34;

    MouseMove() {
        super("mousemove", false, Places.Spot.CORNER);
    }

    @Override
    protected void prepare(Canvas c, Game g, boolean example) {
        w = h = SIDE;
    }

    @Override
    protected void paint(Canvas c) {
        c.frame(0, 0, w, h, colour.get() & 0xFFFFFF | 0x60000000);
        float x = w / 2 + Core.tracker().turnX() * (w / 2 - 4);
        float y = h / 2 + Core.tracker().turnY() * (h / 2 - 4);
        c.fill(x - 2, y - 2, 4, 4, accent.get());
    }
}
