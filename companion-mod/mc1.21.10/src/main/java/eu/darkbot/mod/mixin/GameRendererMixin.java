package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.llamalad7.mixinextras.sugar.Local;
import com.mojang.blaze3d.vertex.PoseStack;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Tints;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.texture.OverlayTexture;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(GameRenderer.class)
abstract class GameRendererMixin {
    @Inject(method = "bobHurt", at = @At("HEAD"), cancellable = true)
    private void darkbot$noShake(PoseStack pose, float partial, CallbackInfo ci) {
        if (Hooks.active() && Features.NO_HURT_CAM.on()) ci.cancel();
    }

    @ModifyReturnValue(method = "overlayTexture", at = @At("RETURN"))
    private OverlayTexture darkbot$hitColour(OverlayTexture games) {
        return Tints.overlay(games);
    }

    @ModifyExpressionValue(method = "getFov", at = @At(value = "INVOKE", target = "Ljava/lang/Integer;intValue()I"))
    private int darkbot$fov(int set) {
        double wanted = Features.FOV.degrees.get();
        return Hooks.active() && Features.FOV.on() && wanted > 0 ? (int) wanted : set;
    }

    /** Without the jump when sprinting; dying and water still count, and so does a spyglass. */
    @ModifyExpressionValue(method = "getFov", at = @At(value = "INVOKE", target = "Lnet/minecraft/util/Mth;lerp(FFF)F", ordinal = 0))
    private float darkbot$still(float faster) {
        if (!Hooks.active() || !Features.FOV.on() || !Features.FOV.still.get()) return faster;
        Minecraft mc = Minecraft.getInstance();
        return mc.player != null && mc.player.isScoping() ? faster : 1;
    }

    /** `world` false: the hand, which does not come nearer. */
    @ModifyReturnValue(method = "getFov", at = @At("RETURN"))
    private float darkbot$zoom(float fov, @Local(argsOnly = true) boolean world) {
        if (!Hooks.active() || !world || ((GameRenderer) (Object) this).isPanoramicMode()) return fov;
        double zoom = Hooks.zoom();
        return zoom == 1 ? fov : Math.max(0.5f, (float) Math.toDegrees(2 * Math.atan(Math.tan(Math.toRadians(fov) / 2) / zoom)));
    }
}
