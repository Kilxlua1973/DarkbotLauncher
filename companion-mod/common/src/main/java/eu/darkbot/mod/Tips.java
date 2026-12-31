package eu.darkbot.mod;

import java.util.Random;

/** One short tip for every time something loads. */
public final class Tips {
    static final int COUNT = 14;
    private static final Random RANDOM = new Random();
    private static long asked;
    private static int now;

    private Tips() {}

    /** The same one as long as somebody asks in every frame. */
    public static String line(long time) {
        if (time - asked > 2000) now = 1 + (now + RANDOM.nextInt(COUNT - 1)) % COUNT;
        asked = time;
        return Texts.of("tip." + now, Keys.name(Core.config().menuKey().get(), Core.game().letter(Core.config().menuKey().get())));
    }
}
