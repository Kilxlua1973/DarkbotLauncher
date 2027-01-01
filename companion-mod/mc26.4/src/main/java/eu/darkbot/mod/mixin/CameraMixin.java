package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.Camera;
import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyArgs;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import org.spongepowered.asm.mixin.injection.invoke.arg.Args;

@Mixin(Camera.class)
abstract class CameraMixin {
    @Shadow
    @Final
    private Minecraft minecraft;

    @Shadow
    private Entity entity;

    /** Where it looks: with a free look as the mouse says, not as the figure stands. Called twice at most, the second time turned around. */
    @ModifyArgs(
        method = "alignWithEntity",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/Camera;setRotation(FF)V", ordinal = 1))
    private void darkbot$look(Args to) {
        if (!Hooks.active() || !Features.FREELOOK.active() || entity != minecraft.player) return;
        to.set(0, Features.FREELOOK.yaw());
        to.set(1, Features.FREELOOK.pitch());
    }

    @Inject(method = "calculateFov", at = @At("RETURN"), cancellable = true)
    private void darkbot$fov(float partial, CallbackInfoReturnable<Float> ci) {
        if (!Hooks.active() || ((Camera) (Object) this).isPanoramicMode()) return;
        float fov = ci.getReturnValueF();
        if (Features.FOV.on()) fov = own(fov);
        double zoom = Features.ZOOM.step(Core.passed());
        if (zoom != 1) fov = (float) Math.toDegrees(2 * Math.atan(Math.tan(Math.toRadians(fov) / 2) / zoom));
        ci.setReturnValue(Math.max(0.5f, fov));
    }

    @Shadow
    private float modifyFovBasedOnDeathOrFluid(float partial, float fov) {
        throw new AssertionError();
    }

    /** Without the jump when sprinting; dying and water still count, and so does a spyglass. */
    private float own(float fov) {
        double wanted = Features.FOV.degrees.get();
        float set = wanted > 0 ? (float) wanted : minecraft.options.fov().get();
        boolean glass = minecraft.player != null && minecraft.player.isScoping();
        if (Features.FOV.still.get() && !glass) return modifyFovBasedOnDeathOrFluid(1, set);
        return fov * set / minecraft.options.fov().get();
    }
}
