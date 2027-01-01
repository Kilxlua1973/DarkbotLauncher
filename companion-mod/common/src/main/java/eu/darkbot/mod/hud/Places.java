package eu.darkbot.mod.hud;

import java.util.ArrayList;
import java.util.List;

/**
 * Where the displays stand that nobody has moved yet: one after the other at the edges, never on top of each other or of one
 * that was moved. Made anew for every frame.
 */
public final class Places {
    /** Where a display belongs as long as it was not moved. */
    public enum Side {
        /** At the left edge, from above. */
        LEFT,
        /** At the right edge, below the icons of the potion effects. */
        RIGHT,
        /** In the corner at the bottom right, upwards. */
        CORNER,
        /** At its own place, see {@link Spot}. */
        OWN
    }

    /**
     * `x`, `y`: a share of the window; `dx`, `dy`: so many GUI units further; `ownX`, `ownY`: which point of the display comes to
     * lie there (0 its left or upper edge, 1 its right or lower one).
     */
    public record Spot(Side side, float x, float y, float dx, float dy, float ownX, float ownY) {
        static final Spot LEFT = new Spot(Side.LEFT, 0, 0, 0, 0, 0, 0);
        static final Spot RIGHT = new Spot(Side.RIGHT, 0, 0, 0, 0, 0, 0);
        static final Spot CORNER = new Spot(Side.CORNER, 0, 0, 0, 0, 0, 0);

        static Spot at(float x, float y, float dx, float dy, float ownX, float ownY) {
            return new Spot(Side.OWN, x, y, dx, dy, ownX, ownY);
        }
    }

    /** Two rows of the game's own icons end here. */
    private static final int BELOW_ICONS = 52;

    private final int width;
    private final int height;
    private final List<Box> taken = new ArrayList<>();

    public Places(int width, int height) {
        this.width = width;
        this.height = height;
    }

    /** Nobody else comes here. */
    void take(Box b) {
        taken.add(b);
    }

    private Box inTheWay(float x, float y, float w, float h) {
        for (Box b : taken) {
            if (x < b.x() + b.w() && b.x() < x + w && y < b.y() + b.h() && b.y() < y + h) return b;
        }
        return null;
    }

    Box find(Spot spot, float w, float h) {
        Box found = switch (spot.side) {
            case OWN -> inside(width * spot.x + spot.dx - w * spot.ownX, height * spot.y + spot.dy - h * spot.ownY, w, h);
            case LEFT -> column(0, 0, w, h, true, true);
            case RIGHT -> column(width - w, Math.min(BELOW_ICONS, height / 4f), w, h, true, false);
            case CORNER -> column(width - w, height - h, w, h, false, false);
        };
        take(found);
        return found;
    }

    private Box inside(float x, float y, float w, float h) {
        return new Box(Math.round(Math.max(0, Math.min(width - w, x))), Math.round(Math.max(0, Math.min(height - h, y))), w, h);
    }

    /** From `x`, `y` on up or down, then in the next column. Down, the last third is left to the chat. */
    private Box column(float x, float y, float w, float h, boolean down, boolean fromLeft) {
        float px = x;
        for (int columns = 0; columns < 12; columns++) {
            float py = y;
            // How far the column that is full reaches into the window.
            float edge = fromLeft ? px + w : px;
            for (int tries = 0; tries < 40; tries++) {
                Box b = inTheWay(px, py, w, h);
                if (b == null) {
                    if (down ? py + h <= Math.max(h, height * 0.7f) : py >= 0) return inside(px, py, w, h);
                    break;
                }
                edge = fromLeft ? Math.max(edge, b.x() + b.w()) : Math.min(edge, b.x());
                py = down ? (float) Math.ceil(b.y() + b.h()) : (float) Math.floor(b.y() - h);
            }
            px = fromLeft ? (float) Math.ceil(edge) : (float) Math.floor(edge - w);
            if (px < 0 || px + w > width) break;
        }
        return inside(x, y, w, h);
    }
}
