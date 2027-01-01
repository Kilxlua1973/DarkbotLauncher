package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Lines;
import net.minecraft.client.renderer.LevelRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyArg;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(LevelRenderer.class)
abstract class LevelRendererMixin {
    /** The second of the two lines: the first one is for players who need a stronger contrast. */
    @ModifyArg(
        method = "renderBlockOutline",
        at = @At(
            value = "INVOKE",
            target = "Lnet/minecraft/client/renderer/LevelRenderer;renderHitOutline(Lcom/mojang/blaze3d/vertex/PoseStack;Lcom/mojang/blaze3d/vertex/VertexConsumer;DDDLnet/minecraft/client/renderer/state/BlockOutlineRenderState;I)V",
            ordinal = 1),
        index = 6)
    private int darkbot$outline(int usual) {
        if (!Hooks.active() || !Features.OUTLINE.on()) return usual;
        Lines.width = Features.OUTLINE.thick.get().floatValue();
        return Features.OUTLINE.colour.get();
    }

    /** By now the lines are drawn; the next ones belong to the game again. */
    @Inject(method = "renderBlockOutline", at = @At("RETURN"))
    private void darkbot$done(CallbackInfo ci) {
        Lines.width = 0;
    }
}
