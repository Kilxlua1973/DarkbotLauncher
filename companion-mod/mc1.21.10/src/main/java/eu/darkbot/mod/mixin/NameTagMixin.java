package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(targets = "net.minecraft.client.renderer.feature.NameTagFeatureRenderer$Storage")
abstract class NameTagMixin {
    @ModifyExpressionValue(method = "add", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/Options;getBackgroundOpacity(F)F"))
    private float darkbot$clear(float dark) {
        return Hooks.active() && Features.NAME_TAGS.on() && Features.NAME_TAGS.clear.get() ? 0 : dark;
    }
}
