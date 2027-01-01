package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.llamalad7.mixinextras.sugar.Local;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.math.Axis;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Lying;
import net.minecraft.client.renderer.entity.ItemEntityRenderer;
import net.minecraft.client.renderer.entity.state.ItemEntityRenderState;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import org.joml.Quaternionfc;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Things on the ground lie there instead of floating and turning. */
@Mixin(ItemEntityRenderer.class)
abstract class ItemEntityMixin {
    private static final String SUBMIT =
        "submit(Lnet/minecraft/client/renderer/entity/state/ItemEntityRenderState;Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/SubmitNodeCollector;Lnet/minecraft/client/renderer/state/CameraRenderState;)V";

    @Inject(
        method = "extractRenderState(Lnet/minecraft/world/entity/item/ItemEntity;Lnet/minecraft/client/renderer/entity/state/ItemEntityRenderState;F)V",
        at = @At("TAIL"))
    private void darkbot$ground(ItemEntity item, ItemEntityRenderState state, float partial, CallbackInfo ci) {
        if (state instanceof Lying l) l.darkbot$lies(item.onGround() || item.isInWater());
    }

    @WrapOperation(method = SUBMIT, at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;translate(FFF)V"))
    private void darkbot$noFloat(PoseStack pose, float x, float y, float z, Operation<Void> move) {
        if (!Hooks.active() || !Features.ITEM_PHYSICS.on()) move.call(pose, x, y, z);
    }

    @WrapOperation(method = SUBMIT, at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;mulPose(Lorg/joml/Quaternionfc;)V"))
    private void darkbot$lie(PoseStack pose, Quaternionfc way, Operation<Void> turn, @Local(argsOnly = true) ItemEntityRenderState state) {
        if (!Hooks.active() || !Features.ITEM_PHYSICS.on()) {
            turn.call(pose, way);
            return;
        }
        AABB box = state.item.getModelBoundingBox();
        boolean flat = box.getZsize() <= 0.0625;
        boolean lies = state instanceof Lying l && l.darkbot$lies();
        // Several of one kind lie on each other; every thing lies in its own direction.
        float half = (float) (flat ? box.getZsize() * (0.5 + 0.75 * (state.count - 1)) : box.getYsize() / 2);
        pose.translate(0, half + 0.005f, 0);
        turn.call(pose, Axis.YP.rotation(state.bobOffset));
        if (!lies) turn.call(pose, Axis.XP.rotation(state.ageInTicks * 0.2f));
        else if (flat) turn.call(pose, Axis.XP.rotation((float) Math.PI / 2));
        Vec3 middle = box.getCenter();
        pose.translate(-middle.x, -middle.y, -middle.z);
    }
}
