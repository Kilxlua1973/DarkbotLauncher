package eu.darkbot.mod.hud;

import eu.darkbot.mod.Game;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.ui.Canvas;
import eu.darkbot.mod.Setting;
import java.util.List;
import java.util.function.BiFunction;

/** A display of one or more lines of text, with its name in front („FPS 144“). */
public class LineElement extends HudElement {
    /** One line: a name (may be empty) and a value. */
    public record Line(String name, String value, int colour) {
        public Line(String name, String value) {
            this(name, value, 0);
        }
    }

    public final Setting.Toggle label;
    private final BiFunction<Game, Boolean, List<Line>> lines;
    private List<Line> now = List.of();

    /** `lines` gets the game and whether an example is wanted; an empty list shows nothing. */
    public LineElement(String id, boolean standard, float x, float y, BiFunction<Game, Boolean, List<Line>> lines) {
        super(id, standard, x, y);
        this.lines = lines;
        this.label = toggle("label", true);
    }

    @Override
    protected void prepare(Canvas c, Game g, boolean example) {
        now = lines.apply(g, example);
        float widest = 0;
        for (Line line : now) widest = Math.max(widest, width(c, line));
        if (now.isEmpty()) return;
        w = widest + 2 * PAD;
        h = now.size() * 10 + 2 * PAD - 2;
    }

    private float width(Canvas c, Line line) {
        return c.textWidth(line.value) + nameWidth(c, line);
    }

    private float nameWidth(Canvas c, Line line) {
        return label.get() && !line.name.isEmpty() ? c.textWidth(line.name) + 4 : 0;
    }

    @Override
    protected void paint(Canvas c) {
        for (int i = 0; i < now.size(); i++) {
            Line line = now.get(i);
            float y = PAD + i * 10;
            float name = nameWidth(c, line);
            if (name > 0) c.text(line.name, PAD, y, accent.get(), shadow.get());
            c.text(line.value, PAD + name, y, line.colour != 0 ? line.colour : colour.get(), shadow.get());
        }
    }

    /** One line with the short name of the display („<id>.short“). */
    static List<Line> one(String id, String value) {
        return value == null ? List.of() : List.of(new Line(Texts.of(id + ".short"), value));
    }
}
