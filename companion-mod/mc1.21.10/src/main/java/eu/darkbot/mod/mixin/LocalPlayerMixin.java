package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.player.LocalPlayer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** The key that throws away what is in the hand. */
@Mixin(LocalPlayer.class)
abstract class LocalPlayerMixin {
    /** The whole stack without holding a second key; with it, one thing. */
    @ModifyVariable(method = "drop(Z)Z", at = @At("HEAD"), argsOnly = true)
    private boolean darkbot$all(boolean all) {
        return Hooks.active() && Features.DROP_STACK.on() ? !all : all;
    }

    @Inject(method = "drop(Z)Z", at = @At("HEAD"), cancellable = true)
    private void darkbot$locked(boolean all, CallbackInfoReturnable<Boolean> ci) {
        int place = ((LocalPlayer) (Object) this).getInventory().getSelectedSlot();
        if (Hooks.active() && Features.SLOT_LOCK.holds(place)) ci.setReturnValue(false);
    }
}
