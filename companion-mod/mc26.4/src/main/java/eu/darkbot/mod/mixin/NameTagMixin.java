package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.renderer.SubmitNodeCollection;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(SubmitNodeCollection.class)
abstract class NameTagMixin {
    @ModifyExpressionValue(
        method = "submitNameTag",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/renderer/state/OptionsRenderState;getBackgroundOpacity(F)F"))
    private float darkbot$clear(float dark) {
        return Hooks.active() && Features.NAME_TAGS.on() && Features.NAME_TAGS.clear.get() ? 0 : dark;
    }
}
