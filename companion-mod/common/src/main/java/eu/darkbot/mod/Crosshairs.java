package eu.darkbot.mod;

import eu.darkbot.mod.ui.Canvas;

/** Draws our own crosshair in the middle of the screen; the menu shows it too. */
public final class Crosshairs {
    private Crosshairs() {}

    static void paint(Canvas c, Features.Crosshair f) {
        paint(c, f, c.width() / 2f, c.height() / 2f);
    }

    public static void paint(Canvas c, Features.Crosshair f, float x, float y) {
        if (f.edge.get()) shape(c, f, x, y, 0xFF000000 & f.colour.get(), 1);
        shape(c, f, x, y, f.colour.get(), 0);
    }

    /** `edge`: so much wider on every side. */
    private static void shape(Canvas c, Features.Crosshair f, float x, float y, int argb, int edge) {
        float t = f.thick.whole();
        float l = f.length.whole();
        float g = f.gap.whole();
        float h = t / 2;
        switch (f.shape.get()) {
            case "dot" -> c.fill(x - h - edge, y - h - edge, t + 2 * edge, t + 2 * edge, argb);
            case "square" -> {
                float r = l + g;
                bar(c, x - r, y - r, 2 * r, t, argb, edge);
                bar(c, x - r, y + r - t, 2 * r, t, argb, edge);
                bar(c, x - r, y - r + t, t, 2 * r - 2 * t, argb, edge);
                bar(c, x + r - t, y - r + t, t, 2 * r - 2 * t, argb, edge);
            }
            case "circle" -> {
                double r = l + g;
                int steps = (int) Math.max(12, r * 8);
                for (int i = 0; i < steps; i++) {
                    double a = 2 * Math.PI * i / steps;
                    bar(c, (float) (x + Math.cos(a) * r) - h, (float) (y + Math.sin(a) * r) - h, t, t, argb, edge);
                }
            }
            case "arrow" -> {
                for (int i = 0; i < l; i++) {
                    bar(c, x - i - h, y + i, t, 1, argb, edge);
                    if (i > 0) bar(c, x + i - h, y + i, t, 1, argb, edge);
                }
            }
            default -> {
                bar(c, x - g - l, y - h, l, t, argb, edge);
                bar(c, x + g, y - h, l, t, argb, edge);
                bar(c, x - h, y - g - l, t, l, argb, edge);
                bar(c, x - h, y + g, t, l, argb, edge);
            }
        }
    }

    private static void bar(Canvas c, float x, float y, float w, float h, int argb, int edge) {
        c.fill(x - edge, y - edge, w + 2 * edge, h + 2 * edge, argb);
    }
}
