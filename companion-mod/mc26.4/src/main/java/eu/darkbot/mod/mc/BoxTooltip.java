package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import java.util.List;
import java.util.Optional;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.inventory.tooltip.ClientTooltipComponent;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.inventory.tooltip.TooltipComponent;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.ItemContainerContents;

/** What is in a shulker box, shown under its name. */
public record BoxTooltip(Inside inside) implements ClientTooltipComponent {
    private static final int ROW = 9;

    /** Every place of the box, empty ones too. */
    public record Inside(List<ItemStack> items) implements TooltipComponent {
        int rows() {
            return Math.ceilDiv(items.size(), ROW);
        }
    }

    public static Optional<TooltipComponent> of(ItemStack stack) {
        return Hooks.active() && Features.SHULKER.on() ? Core.guard(Features.SHULKER, () -> inside(stack), Optional.empty()) : Optional.empty();
    }

    private static Optional<TooltipComponent> inside(ItemStack stack) {
        ItemContainerContents contents = stack.get(DataComponents.CONTAINER);
        if (contents == null) return Optional.empty();
        List<ItemStack> items = contents.itemCopies().limit(6 * ROW).toList();
        return items.stream().allMatch(ItemStack::isEmpty) ? Optional.empty() : Optional.of(new Inside(items));
    }

    @Override
    public int getHeight(Font font) {
        return inside.rows() * 18 + 6;
    }

    @Override
    public int getWidth(Font font) {
        return Math.min(ROW, inside.items.size()) * 18 + 2;
    }

    @Override
    public void extractImage(Font font, int x, int y, int w, int h, GuiGraphicsExtractor g) {
        McCanvas c = new McCanvas(g);
        c.fill(x, y + 1, getWidth(font), inside.rows() * 18 + 2, 0xFF090506);
        c.frame(x, y + 1, getWidth(font), inside.rows() * 18 + 2, Core.theme().line());
        for (int i = 0; i < inside.items.size(); i++) {
            ItemStack one = inside.items.get(i);
            if (one.isEmpty()) continue;
            int px = x + 2 + i % ROW * 18;
            int py = y + 3 + i / ROW * 18;
            g.item(one, px, py, i);
            g.itemDecorations(font, one, px, py, null);
        }
    }
}
