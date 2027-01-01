package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.mojang.blaze3d.vertex.PoseStack;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.ItemInHandRenderer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.entity.HumanoidArm;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.ShieldItem;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ItemInHandRenderer.class)
abstract class HandsMixin {
    /** Always as if the hand were ready: it no longer sinks after a hit. */
    @ModifyExpressionValue(method = "tick", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/player/LocalPlayer;getAttackStrengthScale(F)F"))
    private float darkbot$steady(float real) {
        return Hooks.active() && Features.OLD_ANIMATIONS.on() ? 1 : real;
    }

    @Inject(
        method = "renderArmWithItem",
        at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;pushPose()V", ordinal = 0, shift = At.Shift.AFTER))
    private void darkbot$place(
        AbstractClientPlayer player, float partial, float pitch, InteractionHand hand, float swing, ItemStack stack, float height, PoseStack pose,
        SubmitNodeCollector to, int light, CallbackInfo ci) {
        if (!Hooks.active() || stack.isEmpty()) return;
        if (Features.LOW_SHIELD.on() && stack.getItem() instanceof ShieldItem) pose.translate(0, -Features.LOW_SHIELD.down.get().floatValue() / 100, 0);
        if (!Features.HAND_ITEM.on()) return;
        boolean right = hand == InteractionHand.MAIN_HAND == (player.getMainArm() == HumanoidArm.RIGHT);
        pose.translate(
            Features.HAND_ITEM.right.get().floatValue() / 100 * (right ? 1 : -1),
            Features.HAND_ITEM.up.get().floatValue() / 100,
            -Features.HAND_ITEM.away.get().floatValue() / 100);
    }

    /** Where the thing itself is drawn: only there bigger is really bigger. */
    @Inject(
        method = "renderArmWithItem",
        at = @At(
            value = "INVOKE",
            target = "Lnet/minecraft/client/renderer/ItemInHandRenderer;renderItem(Lnet/minecraft/world/entity/LivingEntity;Lnet/minecraft/world/item/ItemStack;Lnet/minecraft/world/item/ItemDisplayContext;Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/SubmitNodeCollector;I)V"))
    private void darkbot$size(
        AbstractClientPlayer player, float partial, float pitch, InteractionHand hand, float swing, ItemStack stack, float height, PoseStack pose,
        SubmitNodeCollector to, int light, CallbackInfo ci) {
        if (!Hooks.active() || !Features.HAND_ITEM.on()) return;
        float size = Features.HAND_ITEM.size.get().floatValue() / 100;
        pose.scale(size, size, size);
    }
}
