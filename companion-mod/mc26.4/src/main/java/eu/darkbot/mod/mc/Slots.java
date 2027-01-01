package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.ui.Icons;
import java.util.Locale;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.components.inventory.SlotWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.inventory.CreativeModeInventoryScreen;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.ContainerInput;
import net.minecraft.world.inventory.Slot;
import net.minecraft.world.item.ItemStack;

/** Searching in inventory and chests, and places nothing gets out of by accident. */
public final class Slots {
    private static String wanted = "";

    private Slots() {}

    /** The field over the window; null if there is none. */
    public static EditBox field(Screen screen, Font font, int right, int top) {
        wanted = "";
        // The creative inventory has its own search.
        if (!Hooks.active() || !Features.INVENTORY_SEARCH.on() || screen instanceof CreativeModeInventoryScreen) return null;
        EditBox box = new EditBox(font, right - 90, Math.max(2, top - 16), 90, 14, Component.literal(Texts.of("invsearch.hint")));
        box.setHint(Component.literal(Texts.of("invsearch.hint")));
        box.setMaxLength(40);
        box.setResponder(text -> wanted = text.strip().toLowerCase(Locale.ROOT));
        return box;
    }

    private static boolean fits(ItemStack stack) {
        return stack.getHoverName().getString().toLowerCase(Locale.ROOT).contains(wanted)
            || stack.getItemName().getString().toLowerCase(Locale.ROOT).contains(wanted)
            || BuiltInRegistries.ITEM.getKey(stack.getItem()).getPath().contains(wanted);
    }

    public static void paint(GuiGraphicsExtractor g, Slot slot, int x, int y) {
        if (!Hooks.active() || !slot.isActive()) return;
        McCanvas c = new McCanvas(g);
        if (!wanted.isEmpty() && slot.hasItem()) {
            Core.draws(c, Features.INVENTORY_SEARCH, () -> {
                if (fits(slot.getItem())) c.frame(x + 1, y + 1, 16, 16, Core.theme().accent());
                else c.fill(x + 1, y + 1, 16, 16, 0xC0000000);
            });
        }
        if (!locked(slot) || everything()) return;
        Core.draws(c, Features.SLOT_LOCK, () -> {
            c.frame(x, y, 18, 18, Core.theme().accent());
            c.picture(Icons.of("lock"), x + 1, y + 1, 6, 6, Core.theme().accent());
        });
    }

    /** The number in the own inventory, -1 for a place in a chest. */
    private static int own(Slot slot) {
        return slot.container instanceof Inventory ? slot.getContainerSlot() : -1;
    }

    private static boolean locked(Slot slot) {
        return Features.SLOT_LOCK.holds(own(slot));
    }

    /** The creative inventory: whatever goes there comes back with a click, so nothing in it is locked. */
    private static boolean everything() {
        return Minecraft.getInstance().gui.screen() instanceof CreativeModeInventoryScreen;
    }

    public static boolean toggle(Slot slot) {
        if (own(slot) < 0 || everything()) return false;
        Features.SLOT_LOCK.toggle(own(slot));
        Core.game().clickSound();
        return true;
    }

    /** Whether this click would take something away from a locked place. */
    public static boolean stops(SlotWidget widget, int button, ContainerInput how, AbstractContainerMenu menu) {
        if (!Hooks.active() || !Features.SLOT_LOCK.on() || everything()) return false;
        boolean takes = how == ContainerInput.PICKUP || how == ContainerInput.QUICK_MOVE || how == ContainerInput.SWAP || how == ContainerInput.THROW;
        if (takes && widget != null && widget.slot().hasItem() && locked(widget.slot())) return true;
        // With a number key: `button` is the place in the hotbar, 40 the other hand.
        if (how == ContainerInput.SWAP && Features.SLOT_LOCK.holds(button)) return true;
        // A double click collects the same things from everywhere.
        return how == ContainerInput.PICKUP_ALL
            && menu.slots.stream().anyMatch(s -> locked(s) && ItemStack.isSameItemSameComponents(s.getItem(), menu.getCarried()));
    }
}
