package eu.darkbot.mod;

/** Small movements that depend only on the time (in nanoseconds, as {@link System#nanoTime}), not on the number of pictures. */
public final class Motion {
    /** Not seen for this long: the next time is a new one. */
    private static final double AWAY = 0.25;

    private Motion() {}

    static double seconds(long from, long to) {
        return (to - from) / 1e9;
    }

    /** Something appears: from 0 to 1, fast at first and then ever slower. */
    public static final class Opening {
        private boolean seen;
        private long frame;
        private long start;
        private long last;

        /**
         * To be asked in every picture while it is there, with the number of the picture. It opens again only after pictures without it: a slow
         * computer is no reason. And only after a moment: servers often replace a window by the next one.
         */
        public float at(long frame, long now, double duration) {
            if (!seen || frame > this.frame + 1 && seconds(last, now) > AWAY) start = now;
            seen = true;
            this.frame = frame;
            last = now;
            double left = 1 - Math.min(1, Math.max(0, seconds(start, now) / duration));
            return (float) (1 - left * left * left);
        }
    }

    /** Something slides to where it belongs. */
    public static final class Glide {
        private boolean seen;
        private double at;
        private long last;

        public double to(double target, long now, double speed) {
            double passed = seconds(last, now);
            at = !seen || passed > AWAY ? target : target + (at - target) * Math.exp(-Math.max(0, passed) * speed);
            if (Math.abs(at - target) < 0.3) at = target;
            seen = true;
            last = now;
            return at;
        }
    }

    /** Something was pushed away and comes back. */
    public static final class Push {
        private double by;
        private long since;

        public void add(double more, double most, long now, double speed) {
            by = Math.min(most, left(now, speed) + more);
            since = now;
        }

        public double left(long now, double speed) {
            double left = by * Math.exp(-Math.max(0, seconds(since, now)) * speed);
            return left < 0.1 ? 0 : left;
        }
    }
}
