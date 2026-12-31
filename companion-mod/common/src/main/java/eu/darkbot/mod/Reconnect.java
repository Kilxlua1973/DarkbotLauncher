package eu.darkbot.mod;

import java.util.Set;

/** Going back to a server after the connection broke. If the server itself threw somebody out, it waits for a click. */
public final class Reconnect {
    static final int TRIES = 5;
    /** How the game calls a broken connection. Everything else is a reason of the server: „banned“ gets no answer by itself. */
    private static final Set<String> BROKEN = Set.of(
        "disconnect.timeout", "disconnect.lost", "disconnect.genericReason", "disconnect.endOfStream", "disconnect.closed",
        "multiplayer.disconnect.server_shutdown");

    private int tries;
    private long at;

    /** `reason`: the name of the text the game shows, null if the server wrote its own. */
    public void lost(String reason, long now) {
        boolean byItself = Features.RECONNECT.on() && reason != null && BROKEN.contains(reason) && tries < TRIES;
        at = byItself ? now + Math.round(Features.RECONNECT.seconds.get() * 1000) : 0;
    }

    /** Whole seconds until it goes on by itself, -1: it waits for a click. */
    public int left(long now) {
        return at == 0 ? -1 : (int) Math.max(0, Math.ceilDiv(at - now, 1000L));
    }

    /** True once, when the time is over. */
    public boolean due(long now) {
        if (at == 0 || now < at) return false;
        at = 0;
        tries++;
        return true;
    }

    public void stop() {
        at = 0;
    }

    /** It worked: the next time counts from the start. */
    public void playing() {
        tries = 0;
    }
}
