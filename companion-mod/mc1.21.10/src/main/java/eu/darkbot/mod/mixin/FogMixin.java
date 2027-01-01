package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.llamalad7.mixinextras.sugar.Local;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Sky;
import net.minecraft.client.Camera;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.fog.FogRenderer;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.FogType;
import org.joml.Vector4f;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyArgs;
import org.spongepowered.asm.mixin.injection.invoke.arg.Args;

@Mixin(FogRenderer.class)
abstract class FogMixin {
    @ModifyReturnValue(method = "computeFogColor", at = @At("RETURN"))
    private Vector4f darkbot$colour(Vector4f usual, @Local(argsOnly = true) Camera camera, @Local(argsOnly = true) ClientLevel level) {
        return darkbot$air(camera) && level.dimension() == Level.OVERWORLD ? Sky.fog(usual) : usual;
    }

    /** Only the fog in the air: under water, in lava and for a blinded player it belongs to the game. */
    @ModifyArgs(
        method = "setupFog",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/renderer/fog/FogRenderer;updateBuffer(Ljava/nio/ByteBuffer;ILorg/joml/Vector4f;FFFFFF)V"))
    private void darkbot$clear(Args to, Camera camera, int distance, boolean thick, DeltaTracker time, float darkening, ClientLevel level) {
        if (!Hooks.active() || !Features.NO_FOG.on() || !darkbot$air(camera)) return;
        // Start and end of the haze, then start and end of the edge of the world.
        to.set(3, 1_000_000f);
        to.set(4, 2_000_000f);
        to.set(5, 1_000_000f);
        to.set(6, 2_000_000f);
    }

    private static boolean darkbot$air(Camera camera) {
        boolean blind = camera.getEntity() instanceof LivingEntity e && (e.hasEffect(MobEffects.BLINDNESS) || e.hasEffect(MobEffects.DARKNESS));
        return camera.getFluidInCamera() == FogType.NONE && !blind;
    }
}
