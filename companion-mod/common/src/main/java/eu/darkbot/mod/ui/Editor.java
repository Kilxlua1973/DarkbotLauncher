package eu.darkbot.mod.ui;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Feature;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.hud.Box;
import eu.darkbot.mod.hud.HudElement;
import eu.darkbot.mod.hud.Movable;
import java.util.List;

/** Over the running game: every display can be moved, made bigger, set and taken away. In the middle the way to the menu. */
public final class Editor implements View {
    /** So near to the middle a display jumps onto it. */
    private static final float SNAP = 4;

    private static boolean open;
    private Movable dragged;
    private boolean middleX;
    private boolean middleY;

    public Editor() {
        open = true;
    }

    /** The displays are drawn by the editor now, with examples. */
    public static boolean isOpen() {
        return open;
    }

    @Override
    public void closed() {
        open = false;
        Core.save();
    }

    @Override
    public void behind(Canvas c) {
        open = true;
        c.fill(0, 0, c.width(), c.height(), 0x70000000);
        for (Movable m : Features.movable()) if (m instanceof HudElement e) e.render(c, Core.game(), true);
    }

    @Override
    public void draw(Ui ui) {
        Theme t = ui.theme();
        if (dragged != null && !ui.dragging()) dragged = null;
        if (dragged != null) {
            if (middleX) ui.fill(ui.width() / 2, 0, 1, ui.height(), Theme.alpha(t.accent(), 160));
            if (middleY) ui.fill(0, ui.height() / 2, ui.width(), 1, Theme.alpha(t.accent(), 160));
        }
        List<Movable> all = Features.movable();
        Movable over = dragged != null ? dragged : under(ui, all);
        for (Movable m : all) frame(ui, m, m == over);
        if (dragged == null) middle(ui);
        String hint = Texts.of(over == null ? "editor.hint" : "editor.over", over == null ? "" : Texts.name(over.feature()), over == null ? "" : Math.round(over.percent()));
        ui.fill(0, ui.height() - 13, ui.width(), 13, 0xA0000000);
        ui.small(ui.fit(hint, ui.width() - 8, true), 4, ui.height() - 10, 0xFFF5F1F2);
    }

    private static Box box(Ui ui, Movable m) {
        Box b = m.box(ui.canvas().width(), ui.canvas().height());
        float u = ui.unit();
        return b == null ? null : new Box(b.x() * u, b.y() * u, b.w() * u, b.h() * u);
    }

    /** The smallest one under the mouse: a small display on a big one can be taken too. */
    private static Movable under(Ui ui, List<Movable> all) {
        Movable found = null;
        float smallest = Float.MAX_VALUE;
        for (Movable m : all) {
            Box b = box(ui, m);
            if (b == null || !new Box(b.x() - 2, b.y() - 2, b.w() + 4, b.h() + 4).has(ui.mouseX(), ui.mouseY())) continue;
            if (b.w() * b.h() < smallest) {
                smallest = b.w() * b.h();
                found = m;
            }
        }
        return found;
    }

    private void frame(Ui ui, Movable m, boolean over) {
        Box b = box(ui, m);
        if (b == null) return;
        Theme t = ui.theme();
        Feature f = m.feature();
        // At the edge of the window the frame lies on the display, or it could not be seen there.
        float left = Math.max(0, b.x() - 1);
        float top = Math.max(0, b.y() - 1);
        float right = Math.min(ui.width(), b.x() + b.w() + 1);
        float bottom = Math.min(ui.height(), b.y() + b.h() + 1);
        ui.canvas().frame(left, top, right - left, bottom - top, over ? t.accent() : 0x60F5F1F2);
        if (!(m instanceof HudElement)) ui.small(ui.fit(Texts.name(f), b.w() - 4, true), b.x() + 2, b.y() + 2, over ? t.accent() : 0xC0F5F1F2);
        ui.area(b.x() - 2, b.y() - 2, b.w() + 4, b.h() + 4, button -> {
            Movable at = under(ui, Features.movable());
            if (at == null) return;
            if (button == 1) ui.game().show(new Menu(at.feature()));
            else if (button == 0) take(ui, at);
        });
        if (!over || dragged != null) return;
        float x = Math.min(b.x() + b.w() - 21, ui.width() - 22);
        float y = b.y() >= 12 ? b.y() - 11 : b.y() + b.h() + 1;
        // Part of the display for the mouse: the way there must not lose it.
        ui.area(Math.max(0, x) - 2, y - 2, 25, 14, button -> {});
        ui.tool("pencil", Texts.of("editor.set"), Math.max(0, x), y, 10, false, () -> ui.game().show(new Menu(f)));
        ui.tool("close", Texts.of("editor.off"), Math.max(0, x) + 11, y, 10, false, () -> f.set(false));
    }

    private void take(Ui ui, Movable m) {
        Box b = box(ui, m);
        float grabX = ui.mouseX() - b.x();
        float grabY = ui.mouseY() - b.y();
        dragged = m;
        ui.drag(() -> {
            Box now = box(ui, m);
            if (now == null) return;
            float x = ui.mouseX() - grabX;
            float y = ui.mouseY() - grabY;
            middleX = Math.abs(x + now.w() / 2 - ui.width() / 2) < SNAP;
            middleY = Math.abs(y + now.h() / 2 - ui.height() / 2) < SNAP;
            if (middleX) x = (ui.width() - now.w()) / 2;
            if (middleY) y = (ui.height() - now.h()) / 2;
            m.moveTo(x / ui.unit(), y / ui.unit(), ui.canvas().width(), ui.canvas().height());
        });
    }

    private void middle(Ui ui) {
        Theme t = ui.theme();
        float w = 132;
        float x = (ui.width() - w) / 2;
        float y = ui.height() / 2 - 34;
        ui.panel(x, y, w, 68, t.panel(), t.accent());
        ui.area(x, y, w, 68, b -> {});
        Menu.logo(ui, x + (w - Menu.logoWidth(ui)) / 2, y + 7);
        ui.button(Texts.of("menu.open"), "grid", x + 8, y + 22, w - 16, 18, true, () -> ui.game().show(new Menu()));
        String[][] tools = {{"flag", "waypoints"}, {"list", "sets"}, {"gamepad", "games"}, {"camera", "shots"}, {"text", "crosshair"}};
        float step = 22;
        float at = x + (w - tools.length * step + 4) / 2;
        for (String[] tool : tools) {
            ui.tool("crosshair".equals(tool[1]) ? "crosshair" : tool[0], Texts.of("editor." + tool[1]), at, y + 45, 18, false, () -> {
                switch (tool[1]) {
                    case "waypoints" -> ui.game().show(new Menu(Menu.Tab.POINTS));
                    case "sets" -> ui.game().show(new Menu(Menu.Tab.SETS));
                    case "games" -> ui.game().show(new Menu(Menu.Tab.GAMES));
                    case "shots" -> ui.game().openFolder("screenshots");
                    default -> ui.game().show(new Menu(Features.CROSSHAIR));
                }
            });
            at += step;
        }
    }

    @Override
    public boolean scrolled(Ui ui, double by) {
        Movable m = under(ui, Features.movable());
        if (m == null) return false;
        m.resize(m.percent() + (by > 0 ? 10 : -10));
        return true;
    }

    @Override
    public boolean key(Ui ui, int code) {
        if (!Core.config().menuKey().is(code)) return false;
        ui.game().show(null);
        return true;
    }
}
