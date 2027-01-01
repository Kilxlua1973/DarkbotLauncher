package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import eu.darkbot.mod.mc.Connection;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Sizes;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Gui;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(Minecraft.class)
abstract class MinecraftMixin {
    @Shadow
    @Final
    public Gui gui;

    @Inject(method = "tick", at = @At("TAIL"))
    private void darkbot$tick(CallbackInfo ci) {
        Hooks.tick();
    }

    @Inject(method = "renderFrame", at = @At("TAIL"))
    private void darkbot$frameDone(boolean advance, CallbackInfo ci) {
        Hooks.frameDone();
    }

    @ModifyExpressionValue(method = "resizeGui", at = @At(value = "INVOKE", target = "Ljava/lang/Integer;intValue()I"))
    private int darkbot$size(int usual) {
        return Sizes.wanted(usual, gui.screen());
    }

    @Inject(method = "disconnectFromWorld", at = @At("HEAD"), cancellable = true)
    private void darkbot$sure(Component reason, CallbackInfo ci) {
        if (Connection.asks(reason)) ci.cancel();
    }

    @ModifyReturnValue(method = "showOnlyReducedInfo", at = @At("RETURN"))
    private boolean darkbot$place(boolean reduced) {
        return reduced || Hooks.hidesPlace();
    }
}
