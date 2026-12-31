package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Slots;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.inventory.SlotWidget;
import net.minecraft.network.chat.Component;
import net.minecraft.world.inventory.Slot;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(SlotWidget.class)
abstract class SlotMixin extends AbstractWidget {
    @Shadow
    @Final
    private Slot slot;

    private SlotMixin(int x, int y, int w, int h, Component text) {
        super(x, y, w, h, text);
    }

    @Inject(method = "extractWidgetRenderState", at = @At("RETURN"))
    private void darkbot$mark(GuiGraphicsExtractor g, CallbackInfo ci) {
        Slots.paint(g, slot, getX(), getY());
    }
}
