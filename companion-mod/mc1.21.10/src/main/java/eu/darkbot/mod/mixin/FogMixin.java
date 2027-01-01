package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Sky;
import net.minecraft.client.Camera;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.fog.FogData;
import net.minecraft.client.renderer.fog.FogRenderer;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.level.dimension.DimensionType;
import net.minecraft.world.level.material.FogType;
import org.joml.Vector4f;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(FogRenderer.class)
abstract class FogMixin {
    @Inject(method = "computeFogColor", at = @At("TAIL"))
    private void darkbot$colour(Camera camera, float partial, ClientLevel level, int distance, float darkening, Vector4f to, CallbackInfo ci) {
        if (darkbot$air(camera) && level.dimensionType().skybox() == DimensionType.Skybox.OVERWORLD) Sky.fog(to);
    }

    /** Only the fog in the air: under water, in lava and for a blinded player it belongs to the game. */
    @Inject(method = "setupFog", at = @At("RETURN"))
    private void darkbot$clear(Camera camera, int distance, DeltaTracker time, float darkening, ClientLevel level, boolean boss, CallbackInfoReturnable<FogData> ci) {
        if (!Hooks.active() || !Features.NO_FOG.on() || !darkbot$air(camera)) return;
        FogData fog = ci.getReturnValue();
        fog.environmentalStart = fog.renderDistanceStart = 1_000_000;
        fog.environmentalEnd = fog.renderDistanceEnd = 2_000_000;
    }

    private static boolean darkbot$air(Camera camera) {
        boolean blind = camera.entity() instanceof LivingEntity e && (e.hasEffect(MobEffects.BLINDNESS) || e.hasEffect(MobEffects.DARKNESS));
        return camera.getFogType() == FogType.NONE && !blind;
    }
}
