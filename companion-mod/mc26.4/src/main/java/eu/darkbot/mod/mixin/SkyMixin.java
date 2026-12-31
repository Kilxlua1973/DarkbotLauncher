package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Sky;
import net.minecraft.client.Camera;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.SkyRenderer;
import net.minecraft.client.renderer.state.level.SkyRenderState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(SkyRenderer.class)
abstract class SkyMixin {
    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void darkbot$colour(ClientLevel level, float partial, Camera camera, SkyRenderState state, CallbackInfo ci) {
        Sky.colour(state);
    }
}
