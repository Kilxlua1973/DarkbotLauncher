package eu.darkbot.mod.hud;

import eu.darkbot.mod.Feature;
import eu.darkbot.mod.Game;
import eu.darkbot.mod.Group;
import eu.darkbot.mod.Setting;
import eu.darkbot.mod.ui.Canvas;
import com.google.gson.JsonObject;

/**
 * A display on the screen that can be moved. Its place is a share of the free room: 0 is at the left edge, 1 at the right one,
 * whatever the size of the window and of the display.
 */
public abstract class HudElement extends Feature implements Movable {
    protected static final int PAD = 3;

    public final Setting.Number size;
    /** A dark ground behind it. */
    public final Setting.Toggle back;
    public final Setting.Colour backColour;
    public final Setting.Colour colour;
    public final Setting.Colour accent;
    public final Setting.Toggle shadow;

    private final float standardX;
    private final float standardY;
    private float shareX;
    private float shareY;
    private Box box;
    /** Set by {@link #prepare}: how much room it needs, 0 if there is nothing to show. */
    protected float w;
    protected float h;

    protected HudElement(String id, boolean standard, float x, float y) {
        this(id, standard, x, y, true);
    }

    protected HudElement(String id, boolean standard, float x, float y, boolean ground) {
        super(Group.HUD, id, standard);
        standardX = shareX = x;
        standardY = shareY = y;
        size = number("size", 100, 50, 300, 10, " %");
        colour = colour("colour", 0xFFF5F1F2);
        accent = colour("accent", 0xFFFF2D46);
        back = toggle("back", ground);
        backColour = colour("backColour", 0x90000000);
        shadow = toggle("shadow", true);
    }

    /** Reads what it shows and sets {@link #w} and {@link #h}. `example`: in the editor there is always something to see. */
    protected abstract void prepare(Canvas c, Game g, boolean example);

    /** Draws it with its corner at 0, 0. */
    protected abstract void paint(Canvas c);

    public final void render(Canvas c, Game g, boolean example) {
        w = h = 0;
        prepare(c, g, example);
        if (w <= 0 || h <= 0) {
            box = null;
            return;
        }
        float s = (float) (size.get() / 100);
        float x = place(shareX, c.width() - w * s);
        float y = place(shareY, c.height() - h * s);
        box = new Box(x, y, w * s, h * s);
        c.push();
        c.move(x, y);
        if (s != 1) c.scale(s);
        if (back.get()) c.fill(0, 0, w, h, backColour.get());
        paint(c);
        c.pop();
    }

    @Override
    public Feature feature() {
        return this;
    }

    /** Where it was drawn last, null if it showed nothing. */
    @Override
    public Box box(int width, int height) {
        return box;
    }

    /** Its corner should be there. */
    @Override
    public void moveTo(float x, float y, int width, int height) {
        if (box == null) return;
        shareX = share(x, width - box.w());
        shareY = share(y, height - box.h());
        box = new Box(place(shareX, width - box.w()), place(shareY, height - box.h()), box.w(), box.h());
    }

    private static float place(float share, float room) {
        return Math.round(share * Math.max(0, room));
    }

    private static float share(float at, float room) {
        return room <= 0 ? 0 : Math.max(0, Math.min(1, at / room));
    }

    @Override
    public void resize(double percent) {
        size.set(percent);
    }

    @Override
    public double percent() {
        return size.get();
    }

    @Override
    public void reset() {
        shareX = standardX;
        shareY = standardY;
        super.reset();
    }

    @Override
    protected JsonObject save() {
        JsonObject o = super.save();
        o.addProperty("x", Math.round(shareX * 10_000) / 10_000.0);
        o.addProperty("y", Math.round(shareY * 10_000) / 10_000.0);
        return o;
    }

    @Override
    protected void load(JsonObject o) {
        super.load(o);
        shareX = read(o, "x", standardX);
        shareY = read(o, "y", standardY);
    }

    private static float read(JsonObject o, String key, float standard) {
        if (o == null || !o.has(key) || !o.get(key).isJsonPrimitive() || !o.getAsJsonPrimitive(key).isNumber()) return standard;
        float v = o.get(key).getAsFloat();
        return v >= 0 && v <= 1 ? v : standard;
    }
}
