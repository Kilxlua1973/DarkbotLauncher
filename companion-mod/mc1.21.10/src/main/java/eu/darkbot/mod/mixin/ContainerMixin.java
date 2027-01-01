package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Slots;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.ClickType;
import net.minecraft.world.inventory.Slot;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(AbstractContainerScreen.class)
abstract class ContainerMixin extends Screen {
    @Shadow
    protected int imageWidth;

    @Shadow
    protected int leftPos;

    @Shadow
    protected int topPos;

    @Shadow
    @Final
    protected AbstractContainerMenu menu;

    @Shadow
    protected Slot hoveredSlot;

    private EditBox darkbot$field;

    private ContainerMixin(Component title) {
        super(title);
    }

    @Inject(method = "init", at = @At("TAIL"))
    private void darkbot$search(CallbackInfo ci) {
        darkbot$field = Slots.field(this, font, leftPos + imageWidth, topPos);
        if (darkbot$field != null) addRenderableWidget(darkbot$field);
    }

    @Inject(method = "keyPressed", at = @At("HEAD"), cancellable = true)
    private void darkbot$keys(KeyEvent e, CallbackInfoReturnable<Boolean> ci) {
        // Whoever writes in the field does not close the window with an „e“.
        if (darkbot$field != null && darkbot$field.canConsumeInput() && !e.isEscape()) {
            darkbot$field.keyPressed(e);
            ci.setReturnValue(true);
            return;
        }
        if (!Hooks.active() || !Features.SLOT_LOCK.on() || getFocused() instanceof EditBox || !Features.SLOT_LOCK.key.is(e.key())) return;
        if (hoveredSlot != null && Slots.toggle(hoveredSlot)) ci.setReturnValue(true);
    }

    @Inject(method = "slotClicked", at = @At("HEAD"), cancellable = true)
    private void darkbot$keep(Slot slot, int id, int button, ClickType how, CallbackInfo ci) {
        if (Slots.stops(slot, button, how, menu)) ci.cancel();
    }

    @Inject(method = "renderSlot", at = @At("RETURN"))
    private void darkbot$mark(GuiGraphics g, Slot slot, CallbackInfo ci) {
        Slots.paint(g, slot, slot.x - 1, slot.y - 1);
    }
}
