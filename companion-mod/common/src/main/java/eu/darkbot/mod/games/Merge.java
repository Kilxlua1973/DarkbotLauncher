package eu.darkbot.mod.games;

import eu.darkbot.mod.Keys;
import eu.darkbot.mod.ui.Theme;
import eu.darkbot.mod.ui.Ui;
import java.util.Random;

/** Push equal numbers together until there is a 2048. */
final class Merge implements Arcade.Game {
    static final int SIDE = 4;

    private final Random random;
    int[] field = new int[SIDE * SIDE];
    private int points;

    Merge() {
        this(new Random());
    }

    Merge(Random random) {
        this.random = random;
        restart();
    }

    @Override
    public String id() {
        return "merge";
    }

    @Override
    public void restart() {
        field = new int[SIDE * SIDE];
        points = 0;
        add();
        add();
    }

    private void add() {
        int free = 0;
        for (int v : field) if (v == 0) free++;
        if (free == 0) return;
        int at = random.nextInt(free);
        for (int i = 0; i < field.length; i++) {
            if (field[i] == 0 && at-- == 0) {
                field[i] = random.nextInt(10) == 0 ? 4 : 2;
                return;
            }
        }
    }

    @Override
    public int points() {
        return points;
    }

    @Override
    public boolean over() {
        for (int i = 0; i < field.length; i++) {
            if (field[i] == 0) return false;
            if (i % SIDE < SIDE - 1 && field[i] == field[i + 1]) return false;
            if (i < field.length - SIDE && field[i] == field[i + SIDE]) return false;
        }
        return true;
    }

    /** `line`: positions from the wall on. True if something moved. */
    private boolean push(int[] line) {
        int[] out = new int[SIDE];
        int n = 0;
        boolean joined = false;
        for (int at : line) {
            int v = field[at];
            if (v == 0) continue;
            if (n > 0 && out[n - 1] == v && !joined) {
                out[n - 1] = 2 * v;
                points += 2 * v;
                joined = true;
            } else {
                out[n++] = v;
                joined = false;
            }
        }
        boolean moved = false;
        for (int i = 0; i < SIDE; i++) {
            moved |= field[line[i]] != out[i];
            field[line[i]] = out[i];
        }
        return moved;
    }

    boolean move(int dx, int dy) {
        boolean moved = false;
        for (int i = 0; i < SIDE; i++) {
            int[] line = new int[SIDE];
            for (int j = 0; j < SIDE; j++) {
                int along = dx + dy > 0 ? SIDE - 1 - j : j;
                line[j] = dx != 0 ? i * SIDE + along : along * SIDE + i;
            }
            moved |= push(line);
        }
        if (moved) add();
        return moved;
    }

    @Override
    public boolean key(int code) {
        switch (code) {
            case Keys.UP, 'W' -> move(0, -1);
            case Keys.DOWN, 'S' -> move(0, 1);
            case Keys.LEFT, 'A' -> move(-1, 0);
            case Keys.RIGHT, 'D' -> move(1, 0);
            default -> {
                return false;
            }
        }
        return true;
    }

    @Override
    public void draw(Ui ui, float x, float y, float side) {
        Theme t = ui.theme();
        float s = side / SIDE;
        for (int i = 0; i < field.length; i++) {
            float px = x + i % SIDE * s + 1;
            float py = y + i / SIDE * s + 1;
            int v = field[i];
            float heat = v == 0 ? 0 : Math.min(1, (31 - Integer.numberOfLeadingZeros(v)) / 11f);
            ui.fill(px, py, s - 2, s - 2, v == 0 ? t.card() : Theme.mix(t.cardOn(), t.accent(), heat));
            if (v == 0) continue;
            String n = Integer.toString(v);
            ui.text(n, px + (s - 2 - ui.textWidth(n)) / 2, py + s / 2 - 5, heat > 0.4 ? 0xFFFFFFFF : t.text());
        }
    }
}
