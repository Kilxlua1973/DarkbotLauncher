package eu.darkbot.mod.mixin;

import com.mojang.blaze3d.vertex.PoseStack;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(GameRenderer.class)
abstract class GameRendererMixin {
    @Inject(method = "bobHurt", at = @At("HEAD"), cancellable = true)
    private void darkbot$noShake(CameraRenderState camera, PoseStack pose, CallbackInfo ci) {
        if (Hooks.active() && Features.NO_HURT_CAM.on()) ci.cancel();
    }
}
