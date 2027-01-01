package eu.darkbot.mod.mixin;

import com.mojang.blaze3d.vertex.PoseStack;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.renderer.ScreenEffectRenderer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.texture.TextureAtlasSprite;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ScreenEffectRenderer.class)
abstract class FireMixin {
    @Inject(method = "submitFire", at = @At("HEAD"))
    private static void darkbot$lower(PoseStack pose, SubmitNodeCollector to, TextureAtlasSprite fire, CallbackInfo ci) {
        pose.pushPose();
        if (Hooks.active() && Features.LOW_FIRE.on()) pose.translate(0, -Features.LOW_FIRE.down.get().floatValue() / 100, 0);
    }

    @Inject(method = "submitFire", at = @At("TAIL"))
    private static void darkbot$back(PoseStack pose, SubmitNodeCollector to, TextureAtlasSprite fire, CallbackInfo ci) {
        pose.popPose();
    }
}
