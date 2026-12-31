package eu.darkbot.mod.hud;

import eu.darkbot.mod.Feature;
import eu.darkbot.mod.Group;
import eu.darkbot.mod.Setting;
import eu.darkbot.mod.ui.Canvas;

/** Something Minecraft itself shows: moved, bigger or smaller, or not there at all. Off: just as Minecraft shows it. */
public class Part extends Feature implements Movable {
    /** Where Minecraft puts it, roughly: the frame in the editor. */
    public interface Place {
        Box at(int width, int height);
    }

    public final Setting.Toggle hide = toggle("hide", false);
    public final Setting.Number size = number("size", 100, 50, 300, 10, " %");
    /** In hundredths of the window. */
    private final Setting.Number right = number("right", 0, -100, 100, 0.1, " %");
    private final Setting.Number down = number("down", 0, -100, 100, 0.1, " %");
    private final Place place;

    public Part(String id, Place place) {
        super(Group.PARTS, id, false);
        this.place = place;
    }

    /** Before Minecraft draws it. False: it should not draw it, and there is no {@link #end}. */
    public boolean begin(Canvas c) {
        if (on() && hide.get()) return false;
        c.push();
        if (on()) {
            Box b = place.at(c.width(), c.height());
            float s = (float) (size.get() / 100);
            float middleX = b.x() + b.w() / 2;
            float middleY = b.y() + b.h() / 2;
            c.move((float) (right.get() / 100 * c.width()) + middleX, (float) (down.get() / 100 * c.height()) + middleY);
            c.scale(s);
            c.move(-middleX, -middleY);
        }
        return true;
    }

    public void end(Canvas c) {
        c.pop();
    }

    @Override
    public Feature feature() {
        return this;
    }

    @Override
    public Box box(int width, int height) {
        Box b = place.at(width, height);
        float s = (float) (size.get() / 100);
        return new Box(
            (float) (b.x() + b.w() * (1 - s) / 2 + right.get() / 100 * width),
            (float) (b.y() + b.h() * (1 - s) / 2 + down.get() / 100 * height),
            b.w() * s,
            b.h() * s);
    }

    @Override
    public void moveTo(float x, float y, int width, int height) {
        Box now = box(width, height);
        float toX = Math.max(0, Math.min(width - now.w(), x));
        float toY = Math.max(0, Math.min(height - now.h(), y));
        right.set(right.get() + (toX - now.x()) * 100 / width);
        down.set(down.get() + (toY - now.y()) * 100 / height);
    }

    @Override
    public void resize(double percent) {
        size.set(percent);
    }

    @Override
    public double percent() {
        return size.get();
    }
}
