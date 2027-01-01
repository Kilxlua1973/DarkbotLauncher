package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.Camera;
import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyArgs;
import org.spongepowered.asm.mixin.injection.invoke.arg.Args;

@Mixin(Camera.class)
abstract class CameraMixin {
    @Shadow
    private Entity entity;

    /** Where it looks: with a free look as the mouse says, not as the figure stands. */
    @ModifyArgs(method = "setup", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/Camera;setRotation(FF)V", ordinal = 1))
    private void darkbot$look(Args to) {
        if (!Hooks.active() || !Features.FREELOOK.active() || entity != Minecraft.getInstance().player) return;
        to.set(0, Features.FREELOOK.yaw());
        to.set(1, Features.FREELOOK.pitch());
    }
}
