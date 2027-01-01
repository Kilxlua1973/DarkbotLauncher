package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Soft;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(Screen.class)
abstract class ScreenMixin {
    @Shadow
    public abstract boolean isInGameUi();

    /** Inventory and chests without the dark veil. */
    @Inject(method = "extractTransparentBackground", at = @At("HEAD"), cancellable = true)
    private void darkbot$clear(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (Hooks.active() && Features.CLEAR_WINDOWS.on() && isInGameUi() && Minecraft.getInstance().level != null) ci.cancel();
    }

    @WrapOperation(
        method = "extractRenderStateWithTooltipAndSubtitles",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/screens/Screen;extractBackground(Lnet/minecraft/client/gui/GuiGraphicsExtractor;)V"))
    private void darkbot$opens(Screen self, GuiGraphicsExtractor g, Operation<Void> draw) {
        Soft.window(g, self, () -> draw.call(self, g));
    }

    @WrapOperation(
        method = "extractRenderStateWithTooltipAndSubtitles",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/screens/Screen;extractRenderState(Lnet/minecraft/client/gui/GuiGraphicsExtractor;)V"))
    private void darkbot$opensToo(Screen self, GuiGraphicsExtractor g, Operation<Void> draw) {
        Soft.window(g, self, () -> draw.call(self, g));
    }

    @WrapMethod(method = "extractBackground")
    private void darkbot$veil(GuiGraphicsExtractor g, Operation<Void> draw) {
        Soft.veil(g, () -> draw.call(g));
    }
}
