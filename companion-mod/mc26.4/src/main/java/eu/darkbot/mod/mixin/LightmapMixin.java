package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.renderer.LightmapRenderStateExtractor;
import net.minecraft.client.renderer.state.LightmapRenderState;
import org.joml.Vector3fc;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(LightmapRenderStateExtractor.class)
abstract class LightmapMixin {
    @Shadow
    @Final
    public static Vector3fc WHITE;

    @Shadow
    private boolean needsUpdate;

    private boolean darkbot$was;

    /** Bright everywhere: the light every place has anyway becomes white. What the darkness effect takes away stays away. */
    @Inject(method = "extract", at = @At("HEAD"))
    private void darkbot$again(LightmapRenderState state, float partial, CallbackInfo ci) {
        boolean bright = Hooks.active() && Features.FULLBRIGHT.on();
        if (bright != darkbot$was) needsUpdate = true;
        darkbot$was = bright;
    }

    @Inject(method = "extract", at = @At("TAIL"))
    private void darkbot$bright(LightmapRenderState state, float partial, CallbackInfo ci) {
        if (!darkbot$was) return;
        state.ambientColor = WHITE;
        state.bossOverlayWorldDarkening = 0;
    }
}
