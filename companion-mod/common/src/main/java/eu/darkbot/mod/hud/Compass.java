package eu.darkbot.mod.hud;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Game;
import eu.darkbot.mod.Setting;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.Waypoints;
import eu.darkbot.mod.ui.Canvas;
import java.util.List;

/** A strip with the points of the compass that turns with the player; waypoints are marked on it. */
public final class Compass extends HudElement {
    private static final String[] POINTS = {"n", "ne", "e", "se", "s", "sw", "w", "nw"};

    public final Setting.Number wide = number("wide", 160, 80, 320, 10, "");
    public final Setting.Toggle degrees = toggle("degrees", true);
    public final Setting.Toggle marks = toggle("marks", true);
    private float heading;
    private double x;
    private double z;
    private List<Waypoints.Point> points = List.of();

    Compass() {
        super("compass", false, Places.Spot.at(0.5f, 0, 0, 2, 0.5f, 0));
    }

    /** Degrees from the north, clockwise. In Minecraft 0 is the south. */
    static float heading(float yaw) {
        return ((yaw + 180) % 360 + 360) % 360;
    }

    /** The nearest of the eight points: „n“, „ne“ … */
    public static String direction(float yaw) {
        return POINTS[Math.round(heading(yaw) / 45) % 8];
    }

    /** The shortest way from one direction to another, -180 to 180. */
    static float turn(float from, float to) {
        float d = ((to - from) % 360 + 360) % 360;
        return d > 180 ? d - 360 : d;
    }

    /** From here to there, in degrees from the north. */
    static float bearing(double dx, double dz) {
        return ((float) Math.toDegrees(Math.atan2(dx, -dz)) + 360) % 360;
    }

    @Override
    protected void prepare(Canvas c, Game g, boolean example) {
        heading = heading(g.yaw());
        x = g.x();
        z = g.z();
        points = marks.get() ? Core.waypoints().here(g) : List.of();
        w = (float) (double) wide.get();
        h = degrees.get() ? 27 : 17;
    }

    @Override
    protected void paint(Canvas c) {
        float half = w / 2;
        // 180 degrees are to be seen, the outer ones fade out.
        for (int i = 0; i < 24; i++) {
            float off = turn(heading, i * 15) / 90 * half;
            if (Math.abs(off) > half - 6) continue;
            int fade = (int) (255 * Math.min(1, (half - Math.abs(off)) / 24));
            if (i % 3 == 0) {
                String s = Texts.of("dir." + POINTS[i / 3] + ".short");
                int ink = i % 6 == 0 ? accent.get() : colour.get();
                c.text(s, half + off - c.textWidth(s) / 2f, 5, ink & 0xFFFFFF | Math.max(fade, 5) << 24, shadow.get());
            } else {
                c.fill(half + off, 7, 1, 4, colour.get() & 0xFFFFFF | fade / 2 << 24);
            }
        }
        for (Waypoints.Point p : points) {
            float off = turn(heading, bearing(p.x() + 0.5 - x, p.z() + 0.5 - z)) / 90 * half;
            off = Math.max(-half + 3, Math.min(half - 3, off));
            c.fill(half + off - 2, 0, 4, 4, p.colour());
        }
        c.fill(half, 13, 1, 3, accent.get());
        if (degrees.get()) {
            String s = Math.round(heading) % 360 + "°";
            c.text(s, half - c.textWidth(s) / 2f, 17, colour.get(), shadow.get());
        }
    }
}
