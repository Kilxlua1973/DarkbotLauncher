package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Codes;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Slots;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.components.inventory.SlotWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.ContainerInput;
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
    @Final
    protected int imageWidth;

    @Shadow
    protected int leftPos;

    @Shadow
    protected int topPos;

    @Shadow
    @Final
    protected AbstractContainerMenu menu;

    private ContainerMixin(Component title) {
        super(title);
    }

    @Shadow
    protected abstract SlotWidget getHoveredSlot();

    @Inject(method = "init", at = @At("TAIL"))
    private void darkbot$search(CallbackInfo ci) {
        EditBox field = Slots.field(this, font, leftPos + imageWidth, topPos);
        if (field != null) addRenderableWidget(field);
    }

    @Inject(method = "keyPressed", at = @At("HEAD"), cancellable = true)
    private void darkbot$lock(KeyEvent e, CallbackInfoReturnable<Boolean> ci) {
        if (!Hooks.active() || !Features.SLOT_LOCK.on() || isInputCaptured() || !Features.SLOT_LOCK.key.is(Codes.ofKey(e.key()))) return;
        SlotWidget over = getHoveredSlot();
        if (over != null && Slots.toggle(over.slot())) ci.setReturnValue(true);
    }

    @Inject(method = "slotClicked", at = @At("HEAD"), cancellable = true)
    private void darkbot$keep(SlotWidget slot, int id, int button, ContainerInput how, CallbackInfo ci) {
        if (Slots.stops(slot, button, how, menu)) ci.cancel();
    }
}
