package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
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
}
