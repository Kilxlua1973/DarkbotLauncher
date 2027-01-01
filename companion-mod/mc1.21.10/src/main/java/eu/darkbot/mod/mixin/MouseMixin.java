package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.Minecraft;
import net.minecraft.client.MouseHandler;
import net.minecraft.client.input.MouseButtonInfo;
import net.minecraft.client.player.LocalPlayer;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(MouseHandler.class)
abstract class MouseMixin {
    @Shadow
    @Final
    private Minecraft minecraft;

    @Inject(method = "onButton", at = @At("HEAD"), cancellable = true)
    private void darkbot$button(long window, MouseButtonInfo b, int action, CallbackInfo ci) {
        if (window == minecraft.getWindow().handle() && Hooks.button(b, action)) ci.cancel();
    }

    @Inject(method = "onScroll", at = @At("HEAD"), cancellable = true)
    private void darkbot$scroll(long window, double sideways, double by, CallbackInfo ci) {
        if (window == minecraft.getWindow().handle() && Hooks.scroll(by)) ci.cancel();
    }

    /** The figure keeps its direction while somebody looks around. */
    @WrapOperation(method = "turnPlayer", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/player/LocalPlayer;turn(DD)V"))
    private void darkbot$turn(LocalPlayer me, double right, double down, Operation<Void> turn) {
        if (!Hooks.turn(right, down)) turn.call(me, right, down);
    }
}
