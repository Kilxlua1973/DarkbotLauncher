package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.ui.Accounts;
import eu.darkbot.mod.ui.Editor;
import eu.darkbot.mod.ui.Menu;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;

/** Our buttons in the corner at the top left: on the title, in the list of servers and in the pause menu. */
public final class Corner {
    /** Our own server; its address leads to the right port by itself. */
    static final String DARKCRAFT = "mc.dark-bot.eu";

    private Corner() {}

    private static CornerButton accounts(int y) {
        return new CornerButton(6, y, null, () -> Core.game().accountName(), () -> Core.game().show(new Accounts(Minecraft.getInstance()::execute)));
    }

    public static List<CornerButton> title() {
        List<CornerButton> found = new ArrayList<>();
        if (!Hooks.active()) return found;
        found.add(accounts(6));
        found.add(new CornerButton(6, 30, "grid", () -> Texts.of("menu.open"), () -> Core.game().show(new Menu())));
        if (Features.DARKCRAFT.on()) found.add(new CornerButton(6, 54, "server", () -> "DarkCraft", () -> Core.game().connect(DARKCRAFT)));
        return found;
    }

    public static List<CornerButton> servers() {
        return Hooks.active() ? List.of(accounts(6)) : List.of();
    }

    public static List<CornerButton> pause() {
        if (!Hooks.active()) return List.of();
        return List.of(
            new CornerButton(6, 6, "grid", () -> Texts.of("menu.open"), () -> Core.game().show(new Menu())),
            new CornerButton(6, 30, "pencil", () -> Texts.of("menu.edit"), () -> Core.game().show(new Editor())));
    }
}
