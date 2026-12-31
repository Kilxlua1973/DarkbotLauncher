package eu.darkbot.mod.games;

import eu.darkbot.mod.ui.Theme;
import eu.darkbot.mod.ui.Ui;
import java.util.ArrayDeque;
import java.util.Random;

/** Find all mines without stepping on one. */
final class Mines implements Arcade.Game {
    static final int SIDE = 10;
    static final int MINES = 14;
    private static final int[] INK = {0, 0xFF60A5FA, 0xFF4ADE80, 0xFFFF6B6B, 0xFFA78BFA, 0xFFFB923C, 0xFF22D3EE, 0xFFF472B6, 0xFFFBBF24};

    private final Random random;
    boolean[] mine = new boolean[SIDE * SIDE];
    boolean[] seen = new boolean[SIDE * SIDE];
    boolean[] flag = new boolean[SIDE * SIDE];
    private boolean laid;
    private boolean lost;

    Mines() {
        this(new Random());
    }

    Mines(Random random) {
        this.random = random;
    }

    @Override
    public String id() {
        return "mines";
    }

    @Override
    public void restart() {
        mine = new boolean[SIDE * SIDE];
        seen = new boolean[SIDE * SIDE];
        flag = new boolean[SIDE * SIDE];
        laid = lost = false;
    }

    /** Only after the first step: that one never hits. */
    private void lay(int first) {
        laid = true;
        for (int left = MINES; left > 0; ) {
            int at = random.nextInt(mine.length);
            boolean near = Math.abs(at % SIDE - first % SIDE) <= 1 && Math.abs(at / SIDE - first / SIDE) <= 1;
            if (mine[at] || near) continue;
            mine[at] = true;
            left--;
        }
    }

    int around(int at) {
        int n = 0;
        for (int dy = -1; dy <= 1; dy++) {
            for (int dx = -1; dx <= 1; dx++) {
                int x = at % SIDE + dx;
                int y = at / SIDE + dy;
                if (x >= 0 && y >= 0 && x < SIDE && y < SIDE && mine[y * SIDE + x]) n++;
            }
        }
        return n;
    }

    void step(int first) {
        if (over() || flag[first] || seen[first]) return;
        if (!laid) lay(first);
        if (mine[first]) {
            lost = true;
            return;
        }
        ArrayDeque<Integer> next = new ArrayDeque<>();
        next.add(first);
        while (!next.isEmpty()) {
            int at = next.remove();
            if (seen[at] || flag[at]) continue;
            seen[at] = true;
            if (around(at) > 0) continue;
            for (int dy = -1; dy <= 1; dy++) {
                for (int dx = -1; dx <= 1; dx++) {
                    int x = at % SIDE + dx;
                    int y = at / SIDE + dy;
                    if (x >= 0 && y >= 0 && x < SIDE && y < SIDE) next.add(y * SIDE + x);
                }
            }
        }
    }

    @Override
    public int points() {
        int n = 0;
        for (boolean s : seen) if (s) n++;
        return n;
    }

    @Override
    public boolean over() {
        return lost || points() == SIDE * SIDE - MINES;
    }

    @Override
    public boolean key(int code) {
        return false;
    }

    @Override
    public void draw(Ui ui, float x, float y, float side) {
        Theme t = ui.theme();
        float s = side / SIDE;
        for (int i = 0; i < mine.length; i++) {
            int at = i;
            float px = x + i % SIDE * s;
            float py = y + i / SIDE * s;
            boolean open = seen[i] || (over() && mine[i]);
            ui.fill(px, py, s - 1, s - 1, open ? t.card() : ui.over(px, py, s - 1, s - 1) ? t.line() : t.cardOn());
            if (open && mine[i]) ui.icon("bomb", px + 2, py + 2, s - 5, t.accent());
            else if (open && around(i) > 0) ui.text("" + around(i), px + s / 2 - 3, py + s / 2 - 4, INK[around(i)]);
            else if (flag[i]) ui.icon("flag", px + 2, py + 2, s - 5, t.warn());
            ui.area(px, py, s - 1, s - 1, b -> {
                if (over()) return;
                if (b == 1) flag[at] = !flag[at] && !seen[at];
                else step(at);
            });
        }
    }
}
