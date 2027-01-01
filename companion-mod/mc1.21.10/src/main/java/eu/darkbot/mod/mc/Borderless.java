package eu.darkbot.mod.mc;

import eu.darkbot.mod.Features;
import net.minecraft.Util;
import net.minecraft.client.Minecraft;

/** Full screen as a window without a frame: other windows come to the front without the screen going black. */
public final class Borderless {
    private static boolean was;

    private Borderless() {}

    /** What the window of the game can do for it. */
    public interface Again {
        void darkbot$again();
    }

    /** A Mac has its own full screen, and its menu bar would lie on top of ours. */
    static boolean possible() {
        return Util.getPlatform() != Util.OS.OSX;
    }

    public static boolean wanted() {
        return Hooks.active() && Features.BORDERLESS.on();
    }

    /** Whoever switches it in full screen sees it at once. */
    static void tick() {
        if (was == wanted()) return;
        was = wanted();
        ((Again) (Object) Minecraft.getInstance().getWindow()).darkbot$again();
    }
}
