package eu.darkbot.mod.hud;

import eu.darkbot.mod.Game;
import eu.darkbot.mod.Setting;
import eu.darkbot.mod.ui.Canvas;
import java.util.ArrayList;
import java.util.List;

/** What is worn and held, and how much of it is left. */
public final class Armor extends HudElement {
    public final Setting.Choice layout = choice("layout", "down", "across");
    public final Setting.Choice wear = choice("wear", "percent", "points", "none");
    public final Setting.Toggle hands = toggle("hands", true);
    private List<Game.Gear> gear = List.of();
    private float each;

    Armor() {
        super("armor", true, Places.Spot.CORNER);
    }

    @Override
    protected void prepare(Canvas c, Game g, boolean example) {
        gear = new ArrayList<>(g.armor());
        if (hands.get()) {
            if (g.mainHand() != null && g.mainHand().wears()) gear.add(g.mainHand());
            if (g.offHand() != null && g.offHand().wears()) gear.add(g.offHand());
        }
        if (gear.isEmpty() && example) gear = g.sampleArmor();
        if (gear.isEmpty()) return;
        float words = 0;
        for (Game.Gear one : gear) words = Math.max(words, c.textWidth(text(one)));
        each = words > 0 ? 16 + 2 + words : 16;
        boolean down = layout.is("down");
        w = (down ? each : gear.size() * (each + 4) - 4) + 2 * PAD;
        h = (down ? gear.size() * 17 - 1 : 16) + 2;
    }

    private String text(Game.Gear one) {
        if (!one.wears() || wear.is("none")) return "";
        return wear.is("points") ? Integer.toString(one.left()) : one.percent() + "%";
    }

    @Override
    protected void paint(Canvas c) {
        for (int i = 0; i < gear.size(); i++) {
            Game.Gear one = gear.get(i);
            float x = PAD + (layout.is("down") ? 0 : i * (each + 4));
            float y = 1 + (layout.is("down") ? i * 17 : 0);
            c.item(one.stack(), x, y);
            int left = one.percent();
            int ink = left > 50 ? colour.get() : left > 20 ? 0xFFFBBF24 : 0xFFFF6B6B;
            c.text(text(one), x + 18, y + 4, ink, shadow.get());
        }
    }
}
