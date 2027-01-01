package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Tints;
import net.minecraft.client.renderer.texture.OverlayTexture;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyArg;

/** The small picture that is laid over whoever is hit: ours is made just like the one of the game, in another colour. */
@Mixin(OverlayTexture.class)
abstract class OverlayMixin {
    @ModifyArg(
        method = "<init>",
        at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/platform/NativeImage;setPixel(III)V", ordinal = 0),
        index = 2)
    private int darkbot$colour(int red) {
        return Tints.hitColour(red);
    }
}
