package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.gui.components.toasts.AdvancementToast;
import net.minecraft.client.gui.components.toasts.RecipeToast;
import net.minecraft.client.gui.components.toasts.Toast;
import net.minecraft.client.gui.components.toasts.ToastManager;
import net.minecraft.client.gui.components.toasts.TutorialToast;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ToastManager.class)
abstract class ToastMixin {
    @Inject(method = "addToast", at = @At("HEAD"), cancellable = true)
    private void darkbot$quiet(Toast toast, CallbackInfo ci) {
        if (!Hooks.active() || !Features.NO_POPUPS.on()) return;
        if (toast instanceof AdvancementToast && Features.NO_POPUPS.advancements.get()
            || toast instanceof RecipeToast && Features.NO_POPUPS.recipes.get()
            || toast instanceof TutorialToast && Features.NO_POPUPS.hints.get()) ci.cancel();
    }
}
