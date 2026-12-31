package eu.darkbot.mod.mixin;

import com.mojang.blaze3d.vertex.PoseStack;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.renderer.FirstPersonHandsAndItemsRenderer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.state.level.FirstPersonHandsAndItemsRenderState;
import net.minecraft.client.renderer.state.level.PlayerRenderState;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.entity.HumanoidArm;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.ShieldItem;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(FirstPersonHandsAndItemsRenderer.class)
abstract class HandsRendererMixin {
    @Inject(
        method = "submitArmWithItem",
        at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;pushPose()V", ordinal = 0, shift = At.Shift.AFTER))
    private void darkbot$place(
        PlayerRenderState player, FirstPersonHandsAndItemsRenderState hands, float partial, float pitch, InteractionHand hand, float swing,
        ItemStack stack, float height, PoseStack pose, SubmitNodeCollector to, int light, CallbackInfo ci) {
        if (!Hooks.active() || stack.isEmpty()) return;
        if (Features.LOW_SHIELD.on() && stack.getItem() instanceof ShieldItem) pose.translate(0, -Features.LOW_SHIELD.down.get().floatValue() / 100, 0);
        if (!Features.HAND_ITEM.on()) return;
        boolean right = hand == InteractionHand.MAIN_HAND == (player.avatarRenderState.mainArm == HumanoidArm.RIGHT);
        pose.translate(
            Features.HAND_ITEM.right.get().floatValue() / 100 * (right ? 1 : -1),
            Features.HAND_ITEM.up.get().floatValue() / 100,
            -Features.HAND_ITEM.away.get().floatValue() / 100);
    }

    /** Where the thing itself is drawn: only there bigger is really bigger. */
    @Inject(
        method = "submitArmWithItem",
        at = @At(
            value = "INVOKE",
            target = "Lnet/minecraft/client/renderer/item/ItemStackRenderState;submit(Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/SubmitNodeCollector;III)V"))
    private void darkbot$size(
        PlayerRenderState player, FirstPersonHandsAndItemsRenderState hands, float partial, float pitch, InteractionHand hand, float swing,
        ItemStack stack, float height, PoseStack pose, SubmitNodeCollector to, int light, CallbackInfo ci) {
        if (!Hooks.active() || !Features.HAND_ITEM.on()) return;
        float size = Features.HAND_ITEM.size.get().floatValue() / 100;
        pose.scale(size, size, size);
    }
}
