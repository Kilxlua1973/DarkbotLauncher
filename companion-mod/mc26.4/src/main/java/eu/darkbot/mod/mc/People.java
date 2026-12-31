package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.ui.PlayerMenu;
import java.util.UUID;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.network.chat.ClickEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.HoverEvent;
import net.minecraft.network.chat.Style;
import net.minecraft.world.entity.EntityTypes;

/** Finds out whose name was clicked. */
public final class People {
    private People() {}

    public static boolean open(Style style) {
        if (style == null) return false;
        String name = null;
        UUID id = null;
        if (style.getHoverEvent() instanceof HoverEvent.ShowEntity shown && shown.entity().type == EntityTypes.PLAYER) {
            id = shown.entity().uuid;
            name = shown.entity().name.map(Component::getString).orElse(null);
        }
        if (name == null && style.getClickEvent() instanceof ClickEvent.SuggestCommand c && c.command().matches("/(tell|msg|w) \\w{1,16} ?")) name = c.command().split(" ")[1];
        if (name == null) name = style.getInsertion();
        if (name == null || !name.matches("\\w{1,16}")) return false;
        PlayerInfo there = Minecraft.getInstance().getConnection() == null ? null : Minecraft.getInstance().getConnection().getPlayerInfo(name);
        if (id == null && there != null) id = there.getProfile().id();
        if (id == null && there == null) return false;
        Core.game().show(new PlayerMenu(name, id == null ? null : id.toString()));
        return true;
    }
}
