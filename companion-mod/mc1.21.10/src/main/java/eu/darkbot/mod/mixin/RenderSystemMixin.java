package eu.darkbot.mod.mixin;

import com.mojang.blaze3d.systems.RenderSystem;
import eu.darkbot.mod.mc.Lines;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

@Mixin(RenderSystem.class)
abstract class RenderSystemMixin {
    @ModifyVariable(method = "lineWidth", at = @At("HEAD"), argsOnly = true)
    private static float darkbot$thick(float usual) {
        return Lines.width > 0 ? Lines.width : usual;
    }
}
