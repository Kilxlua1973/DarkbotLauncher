package eu.darkbot.mod.ui;

import eu.darkbot.mod.Game;
import eu.darkbot.mod.Keys;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import java.util.function.DoubleConsumer;
import java.util.function.IntConsumer;

/**
 * Buttons, switches and fields. Everything is drawn anew in every frame, and while drawing a part says what a click on it does.
 * Lengths are ours: as big as fits, and whole pixels of the screen, so that the letters stay sharp.
 */
public final class Ui {
    public static final int LINE = 9;

    private record Area(float x, float y, float w, float h, IntConsumer click) {
        boolean has(float mx, float my) {
            return mx >= x && my >= y && mx < x + w && my < y + h;
        }
    }

    private record Clip(float x, float y, float w, float h) {}

    private record Scroll(String id, Clip where, float most) {}

    private final Game game;
    private final List<Area> areas = new ArrayList<>();
    private final List<Scroll> scrolls = new ArrayList<>();
    private final Map<String, Float> offsets = new HashMap<>();
    private Theme theme = Theme.DARK;
    private Canvas c;
    private float scale = 1;
    private float tiny = 1;
    private float mx;
    private float my;
    private Clip clip;
    private DoubleConsumer drag;
    private String focus;
    private String text = "";
    private int most;
    private Consumer<String> typing;
    private Runnable enter;
    private IntConsumer waiting;
    private String waitingFor;
    private String hint;

    public Ui(Game game) {
        this.game = game;
    }

    /** Pixels per unit of ours: the window should be about 500 × 280 of them, at least 420 × 236. */
    static int pixels(int width, int height) {
        int p = Math.min(width / 500, height / 280);
        return p > 1 ? p : Math.max(1, Math.min(2, Math.min(width / 420, height / 236)));
    }

    public void begin(Canvas canvas, Theme theme, double mouseX, double mouseY) {
        c = canvas;
        this.theme = theme;
        int gui = Math.max(1, canvas.pixels());
        int own = pixels(canvas.width() * gui, canvas.height() * gui);
        scale = (float) own / gui;
        tiny = own >= 3 ? (own - 1f) / own : 1;
        mx = (float) mouseX / scale;
        my = (float) mouseY / scale;
        clip = null;
        hint = null;
        areas.clear();
        scrolls.clear();
        // A field that is gone gets nothing any more.
        typing = null;
        c.push();
        c.scale(scale);
    }

    public void end() {
        if (hint != null) {
            List<String> lines = wrap(hint, 170, true);
            float w = 0;
            for (String line : lines) w = Math.max(w, smallWidth(line));
            float h = lines.size() * smallLine() + 6;
            float x = Math.min(mx + 6, width() - w - 10);
            float y = my + 14 + h > height() ? my - h - 4 : my + 12;
            fill(x, y, w + 8, h, theme.panel());
            c.frame(x, y, w + 8, h, theme.accent());
            for (int i = 0; i < lines.size(); i++) small(lines.get(i), x + 4, y + 4 + i * smallLine(), theme.text());
        }
        c.pop();
    }

    public Game game() {
        return game;
    }

    public Canvas canvas() {
        return c;
    }

    public Theme theme() {
        return theme;
    }

    public float width() {
        return c.width() / scale;
    }

    public float height() {
        return c.height() / scale;
    }

    /** One GUI unit of the game in ours. */
    public float unit() {
        return 1 / scale;
    }

    public float mouseX() {
        return mx;
    }

    public float mouseY() {
        return my;
    }

    public boolean over(float x, float y, float w, float h) {
        return new Area(x, y, w, h, null).has(mx, my) && (clip == null || new Area(clip.x, clip.y, clip.w, clip.h, null).has(mx, my));
    }

    // ---- drawing

    public void fill(float x, float y, float w, float h, int argb) {
        c.fill(x, y, w, h, argb);
    }

    public void panel(float x, float y, float w, float h, int back, int line) {
        c.fill(x, y, w, h, back);
        c.frame(x, y, w, h, line);
    }

    public void text(String s, float x, float y, int argb) {
        c.text(s, x, y, argb, false);
    }

    public void small(String s, float x, float y, int argb) {
        c.push();
        c.move(x, y);
        c.scale(tiny);
        c.text(s, 0, 0, argb, false);
        c.pop();
    }

    public float textWidth(String s) {
        return c.textWidth(s);
    }

    public float smallWidth(String s) {
        return c.textWidth(s) * tiny;
    }

    public float smallLine() {
        return LINE * tiny + 1;
    }

    /** Cut off with „…“ if it is too long. */
    public String fit(String s, float w, boolean small) {
        float f = small ? tiny : 1;
        if (c.textWidth(s) * f <= w) return s;
        int n = s.length();
        while (n > 0 && c.textWidth(s.substring(0, n) + "…") * f > w) n--;
        return s.substring(0, n).stripTrailing() + "…";
    }

    public List<String> wrap(String s, float w, boolean small) {
        float f = small ? tiny : 1;
        List<String> lines = new ArrayList<>();
        StringBuilder line = new StringBuilder();
        for (String word : s.split(" ")) {
            if (!line.isEmpty() && c.textWidth(line + " " + word) * f > w) {
                lines.add(line.toString());
                line.setLength(0);
            }
            if (!line.isEmpty()) line.append(' ');
            line.append(word);
        }
        lines.add(line.toString());
        return lines;
    }

    public void icon(String name, float x, float y, float size, int argb) {
        c.picture(Icons.of(name), x, y, size, size, argb);
    }

    // ---- things to click

    /** `click` gets the mouse button: 0 left, 1 right. */
    public void area(float x, float y, float w, float h, IntConsumer click) {
        if (clip != null) {
            float x1 = Math.min(x + w, clip.x + clip.w);
            float y1 = Math.min(y + h, clip.y + clip.h);
            x = Math.max(x, clip.x);
            y = Math.max(y, clip.y);
            w = x1 - x;
            h = y1 - y;
            if (w <= 0 || h <= 0) return;
        }
        areas.add(new Area(x, y, w, h, click));
    }

    public void button(String label, String icon, float x, float y, float w, float h, boolean primary, Runnable click) {
        boolean over = over(x, y, w, h);
        int back = primary ? theme.primary() : theme.card();
        fill(x, y, w, h, over ? Theme.mix(back, theme.accent(), 0.25f) : back);
        c.frame(x, y, w, h, primary ? theme.accent() : theme.line());
        int colour = primary ? theme.onPrimary() : theme.text();
        String shown = fit(label, w - 8 - (icon == null ? 0 : 12), false);
        float all = c.textWidth(shown) + (icon == null ? 0 : shown.isEmpty() ? 9 : 12);
        float at = x + (w - all) / 2;
        if (icon != null) {
            icon(icon, at, y + (h - 9) / 2, 9, colour);
            at += 12;
        }
        text(shown, at, y + (h - 8) / 2, colour);
        area(x, y, w, h, b -> {
            if (b != 0) return;
            game.clickSound();
            click.run();
        });
    }

    /** A small square button with only a picture; `hint` says what it does. */
    public void tool(String icon, String hint, float x, float y, float size, boolean on, Runnable click) {
        boolean over = over(x, y, size, size);
        panel(x, y, size, size, on ? theme.cardOn() : theme.card(), over || on ? theme.accent() : theme.line());
        icon(icon, x + (size - 9) / 2, y + (size - 9) / 2, 9, over || on ? theme.accent() : theme.text());
        if (over) hint(hint);
        area(x, y, size, size, b -> {
            if (b != 0) return;
            game.clickSound();
            click.run();
        });
    }

    public void hint(String s) {
        hint = s;
    }

    /** 18 × 10 */
    public void toggle(float x, float y, boolean on) {
        panel(x, y, 18, 10, on ? theme.primary() : theme.back(), on ? theme.accent() : theme.soft());
        fill(on ? x + 10 : x + 2, y + 2, 6, 6, on ? 0xFFFFFFFF : theme.soft());
    }

    /** A track from 0 to 1; `move` gets the new place while the button is held. */
    public void slider(float x, float y, float w, double at, DoubleConsumer move) {
        fill(x, y + 4, w, 2, theme.line());
        fill(x, y + 4, (float) (w * at), 2, theme.accent());
        float knob = (float) (x + (w - 4) * at);
        fill(knob, y, 4, 10, over(x, y, w, 10) ? theme.accent() : theme.text());
        grab(x, y, w, 10, move);
    }

    /** Calls `move` with 0 to 1 from the click on until the button is let go. */
    public void grab(float x, float y, float w, float h, DoubleConsumer move) {
        area(x, y, w, h, b -> {
            if (b != 0) return;
            DoubleConsumer at = m -> move.accept(Math.max(0, Math.min(1, (m - x - 2) / (w - 4))));
            at.accept(mx);
            drag = ignored -> at.accept(mx);
        });
    }

    /** From now until the button is let go, `move` is called in every step. */
    public void drag(Runnable move) {
        drag = ignored -> move.run();
    }

    /** A line to write in. `change` gets every new text, `done` is called on Enter. */
    public void field(String id, String value, String empty, int max, float x, float y, float w, Consumer<String> change, Runnable done) {
        boolean mine = id.equals(focus);
        if (mine) {
            typing = change;
            enter = done;
            most = max;
            text = value;
        }
        panel(x, y, w, 14, theme.back(), mine ? theme.accent() : theme.line());
        String shown = value;
        while (c.textWidth(shown) > w - 12) shown = shown.substring(1);
        if (value.isEmpty() && !mine) text(fit(empty, w - 8, false), x + 4, y + 3, theme.soft());
        else text(shown, x + 4, y + 3, theme.text());
        if (mine && System.currentTimeMillis() / 500 % 2 == 0) fill(x + 5 + c.textWidth(shown), y + 3, 1, 8, theme.accent());
        area(x, y, w, 14, b -> {
            focus = id;
            if (b == 1) change.accept("");
        });
    }

    public void focus(String id) {
        focus = id;
    }

    /** The next key goes to `key`; Esc means none. */
    public void waitForKey(String id, IntConsumer key) {
        waitingFor = id;
        waiting = key;
    }

    public boolean waitsFor(String id) {
        return id.equals(waitingFor);
    }

    /** Everything until {@link #scrollEnd} is moved up by as much as was scrolled. Answer: that much. */
    public float scroll(String id, float x, float y, float w, float h, float content) {
        float most = Math.max(0, content - h);
        float at = Math.min(most, offsets.getOrDefault(id, 0f));
        clip = new Clip(x, y, w, h);
        scrolls.add(new Scroll(id, clip, most));
        c.clip(x, y, w, h);
        if (most > 0) {
            float bar = Math.max(12, h * h / content);
            fill(x + w - 3, y, 3, h, Theme.alpha(theme.line(), 90));
            fill(x + w - 3, y + (h - bar) * at / most, 3, bar, theme.accent());
        }
        return at;
    }

    public void scrollEnd() {
        clip = null;
        c.unclip();
    }

    public void scrollTo(String id, float at) {
        offsets.put(id, at);
    }

    // ---- what the game passes on

    public boolean pressed(int button) {
        if (waiting != null) {
            answer(Keys.MOUSE + button);
            return true;
        }
        String was = focus;
        focus = null;
        for (int i = areas.size() - 1; i >= 0; i--) {
            if (areas.get(i).has(mx, my)) {
                areas.get(i).click.accept(button);
                return true;
            }
        }
        return was != null;
    }

    public void moved(double mouseX, double mouseY) {
        mx = (float) mouseX / scale;
        my = (float) mouseY / scale;
        if (drag != null) drag.accept(mx);
    }

    public void released() {
        drag = null;
    }

    public boolean dragging() {
        return drag != null;
    }

    public boolean scrolled(double by) {
        for (int i = scrolls.size() - 1; i >= 0; i--) {
            Scroll s = scrolls.get(i);
            if (new Area(s.where.x, s.where.y, s.where.w, s.where.h, null).has(mx, my)) {
                float at = Math.min(s.most, offsets.getOrDefault(s.id, 0f));
                offsets.put(s.id, (float) Math.max(0, Math.min(s.most, at - by * 24)));
                return true;
            }
        }
        return false;
    }

    private void answer(int code) {
        IntConsumer to = waiting;
        waiting = null;
        waitingFor = null;
        to.accept(code);
    }

    /** True: used, the window itself does not get it. */
    public boolean key(int code, boolean control) {
        if (waiting != null) {
            answer(code == Keys.ESCAPE ? Keys.NONE : code);
            return true;
        }
        if (focus == null || typing == null) return false;
        if (code == Keys.ESCAPE) {
            focus = null;
        } else if (code == Keys.ENTER || code == Keys.KEYPAD_ENTER) {
            Runnable done = enter;
            focus = null;
            if (done != null) done.run();
        } else if (code == Keys.BACKSPACE) {
            if (!text.isEmpty()) write(control ? "" : text.substring(0, text.offsetByCodePoints(text.length(), -1)));
        } else if (control && code == 'V') {
            typed(game.pasted());
        } else if (control && code == 'C') {
            game.copy(text);
        }
        return true;
    }

    /** Whether somebody writes in a field: the game has to be told that it wants letters. */
    public boolean writing() {
        return focus != null && typing != null;
    }

    public boolean typed(String more) {
        if (focus == null || typing == null) return false;
        String clean = more.replaceAll("[\\p{Cntrl}\\u00a7]", "");
        if (!clean.isEmpty()) write(text + clean);
        return true;
    }

    private void write(String s) {
        text = s.length() > most ? s.substring(0, most) : s;
        typing.accept(text);
    }
}
