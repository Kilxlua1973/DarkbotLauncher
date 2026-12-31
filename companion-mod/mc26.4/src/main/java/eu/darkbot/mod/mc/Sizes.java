package eu.darkbot.mod.mc;

import eu.darkbot.mod.Features;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ChatScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;

/** Windows in another size than the displays. */
public final class Sizes {
    private Sizes() {}

    /** The size for this window; `usual`: what is set in the game, 0 is automatic. */
    public static int wanted(int usual, Screen screen) {
        // Ours have to lie exactly on the displays they move, and one writes on top of them.
        if (!Hooks.active() || !Features.MENU_SIZE.on() || screen == null || screen instanceof ViewScreen || screen instanceof ChatScreen) return usual;
        double own = screen instanceof AbstractContainerScreen ? Features.MENU_SIZE.inventory.get() : Features.MENU_SIZE.menus.get();
        return own > 0 ? (int) own : usual;
    }

    public static void apply(Screen screen) {
        if (!Hooks.active()) return;
        Minecraft mc = Minecraft.getInstance();
        int scale = mc.getWindow().calculateScale(wanted(mc.options.guiScale().get(), screen), mc.isEnforceUnicode());
        if (scale != mc.getWindow().getGuiScale()) mc.getWindow().setGuiScale(scale);
    }
}
