package eu.darkbot.mod;

import java.util.ArrayDeque;

/** Counts what the game does not say by itself: clicks, speed, hits, the pace of the server. Times in milliseconds. */
public final class Tracker {
    /** So long a hit counts for „in a row“ and its distance is shown. */
    static final long HIT_KEEPS = 3000;

    private final ArrayDeque<Long> left = new ArrayDeque<>();
    private final ArrayDeque<Long> right = new ArrayDeque<>();
    private final ArrayDeque<Long> pace = new ArrayDeque<>();
    private double lastX;
    private double lastY;
    private double lastZ;
    private boolean moved;
    private double flat;
    private double full;
    private int combo;
    private double reach;
    private long hitAt = Long.MIN_VALUE / 2;
    private long hurtAt = Long.MIN_VALUE / 2;
    private long jumpReset = -1;
    private float turnX;
    private float turnY;

    public void click(boolean leftButton, long now) {
        (leftButton ? left : right).addLast(now);
    }

    /** Clicks in the last second. */
    public int clicks(boolean leftButton, long now) {
        ArrayDeque<Long> q = leftButton ? left : right;
        while (!q.isEmpty() && now - q.peekFirst() >= 1000) q.removeFirst();
        return q.size();
    }

    /** Once per tick, 20 times a second. */
    public void position(double x, double y, double z) {
        double dx = x - lastX;
        double dy = y - lastY;
        double dz = z - lastZ;
        double step = Math.sqrt(dx * dx + dz * dz);
        // A teleport is not a speed.
        boolean jumped = !moved || step > 10 || Math.abs(dy) > 20;
        flat = jumped ? 0 : step * 20;
        full = jumped ? 0 : Math.sqrt(step * step + dy * dy) * 20;
        lastX = x;
        lastY = y;
        lastZ = z;
        moved = true;
    }

    /** Blocks per second. */
    public double speed(boolean withHeight) {
        return withHeight ? full : flat;
    }

    /** The player hit something `distance` blocks away. */
    public void hit(double distance, long now) {
        combo = now - hitAt > HIT_KEEPS ? 1 : combo + 1;
        reach = distance;
        hitAt = now;
    }

    /** The player was hurt: the row of hits is over. */
    public void hurt(long now) {
        combo = 0;
        hurtAt = now;
    }

    public int combo(long now) {
        return now - hitAt > HIT_KEEPS ? 0 : combo;
    }

    /** Distance of the last hit, below 0 if that was too long ago. */
    public double reach(long now) {
        return now - hitAt > HIT_KEEPS ? -1 : reach;
    }

    public void jump(long now) {
        if (now - hurtAt < 1000) jumpReset = now - hurtAt;
    }

    /** Milliseconds between the last hit taken and the jump after it, below 0 if there was none. */
    public long jumpReset() {
        return jumpReset;
    }

    /** The server sends the time once in 20 of its ticks. */
    public void timePacket(long now) {
        pace.addLast(now);
        while (pace.size() > 11) pace.removeFirst();
    }

    /** Ticks per second of the server, below 0 as long as it is unknown. */
    public double tps(long now) {
        if (pace.size() < 3) return -1;
        // Nothing for a while: the server hangs, that counts too.
        long since = now - pace.peekLast();
        long span = pace.peekLast() - pace.peekFirst() + (since > 1500 ? since : 0);
        double seconds = pace.size() - 1 + (since > 1500 ? 1 : 0);
        return Math.min(20, 20_000 * seconds / Math.max(1, span));
    }

    /** The mouse was moved, in pixels. It swings back to the middle by itself. */
    public void turn(double dx, double dy) {
        turnX = (float) Math.max(-60, Math.min(60, turnX + dx));
        turnY = (float) Math.max(-60, Math.min(60, turnY + dy));
    }

    void tick() {
        turnX *= 0.6f;
        turnY *= 0.6f;
    }

    /** -1 to 1 */
    public float turnX() {
        return turnX / 60;
    }

    public float turnY() {
        return turnY / 60;
    }

    /** Another world: nothing of the old one counts. */
    public void reset() {
        pace.clear();
        moved = false;
        combo = 0;
        jumpReset = -1;
        hitAt = hurtAt = Long.MIN_VALUE / 2;
    }
}
