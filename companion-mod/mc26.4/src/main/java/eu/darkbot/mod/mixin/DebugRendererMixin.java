package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.gui.components.debug.DebugScreenEntries;
import net.minecraft.client.gui.components.debug.DebugScreenEntryList;
import net.minecraft.client.renderer.culling.Frustum;
import net.minecraft.client.renderer.debug.DebugRenderer;
import net.minecraft.resources.ResourceKey;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(DebugRenderer.class)
abstract class DebugRendererMixin {
    private boolean darkbot$boxes;

    @Shadow
    public abstract void refreshRendererList();

    @Inject(method = "emitGizmos", at = @At("HEAD"))
    private void darkbot$again(Frustum frustum, double x, double y, double z, float partial, CallbackInfo ci) {
        boolean boxes = Hooks.active() && Features.HITBOXES.on();
        if (boxes == darkbot$boxes) return;
        darkbot$boxes = boxes;
        refreshRendererList();
    }

    @WrapOperation(
        method = "refreshRendererList",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/components/debug/DebugScreenEntryList;isCurrentlyEnabled(Lnet/minecraft/resources/ResourceKey;)Z"))
    private boolean darkbot$hitboxes(DebugScreenEntryList list, ResourceKey<?> key, Operation<Boolean> asked) {
        return asked.call(list, key) || darkbot$boxes && key == DebugScreenEntries.ENTITY_HITBOXES;
    }
}
