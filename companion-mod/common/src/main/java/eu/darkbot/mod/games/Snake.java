package eu.darkbot.mod.games;

import eu.darkbot.mod.Keys;
import eu.darkbot.mod.ui.Ui;
import java.util.ArrayDeque;
import java.util.Random;

final class Snake implements Arcade.Game {
    static final int SIDE = 17;
    private static final long STEP = 130;

    private final Random random;
    /** Head first, y * SIDE + x. */
    private final ArrayDeque<Integer> body = new ArrayDeque<>();
    private final ArrayDeque<int[]> turns = new ArrayDeque<>();
    private int dx;
    private int dy;
    private int apple;
    private boolean over;
    private long last;

    Snake() {
        this(new Random());
    }

    Snake(Random random) {
        this.random = random;
        restart();
    }

    @Override
    public String id() {
        return "snake";
    }

    @Override
    public void restart() {
        body.clear();
        turns.clear();
        for (int i = 0; i < 3; i++) body.addLast(SIDE / 2 * SIDE + SIDE / 2 - i);
        dx = 1;
        dy = 0;
        over = false;
        last = 0;
        place();
    }

    private void place() {
        do apple = random.nextInt(SIDE * SIDE);
        while (body.contains(apple));
    }

    @Override
    public int points() {
        return body.size() - 3;
    }

    @Override
    public boolean over() {
        return over;
    }

    void step() {
        if (over) return;
        if (!turns.isEmpty()) {
            int[] to = turns.removeFirst();
            // Not back into itself.
            if (to[0] != -dx || to[1] != -dy) {
                dx = to[0];
                dy = to[1];
            }
        }
        int x = body.peekFirst() % SIDE + dx;
        int y = body.peekFirst() / SIDE + dy;
        int to = y * SIDE + x;
        boolean eats = to == apple;
        int tail = body.peekLast();
        if (x < 0 || y < 0 || x >= SIDE || y >= SIDE || (body.contains(to) && to != tail)) {
            over = true;
            return;
        }
        if (!eats) body.removeLast();
        body.addFirst(to);
        if (body.size() == SIDE * SIDE) over = true;
        else if (eats) place();
    }

    @Override
    public boolean key(int code) {
        int[] to = switch (code) {
            case Keys.UP, 'W' -> new int[] {0, -1};
            case Keys.DOWN, 'S' -> new int[] {0, 1};
            case Keys.LEFT, 'A' -> new int[] {-1, 0};
            case Keys.RIGHT, 'D' -> new int[] {1, 0};
            default -> null;
        };
        if (to == null) return false;
        if (turns.size() < 2) turns.addLast(to);
        // It waits for the first key.
        if (last == 0) last = System.currentTimeMillis();
        return true;
    }

    @Override
    public void draw(Ui ui, float x, float y, float side) {
        long now = System.currentTimeMillis();
        while (last != 0 && now - last >= STEP) {
            // After a long break it does not run ahead.
            last = now - last > 1000 ? now : last + STEP;
            step();
        }
        float s = side / SIDE;
        ui.fill(x + apple % SIDE * s + 1, y + apple / SIDE * s + 1, s - 2, s - 2, ui.theme().good());
        int i = 0;
        for (int at : body) ui.fill(x + at % SIDE * s, y + at / SIDE * s, s - 0.5f, s - 0.5f, i++ == 0 ? ui.theme().accent() : ui.theme().primary());
    }
}
