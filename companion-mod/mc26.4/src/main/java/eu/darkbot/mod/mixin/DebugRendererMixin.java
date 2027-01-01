package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.renderer.culling.Frustum;
import net.minecraft.client.renderer.debug.DebugRenderer;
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

    /** The list of what is drawn is only made anew when something changes; see {@link DebugEntriesMixin}. */
    @Inject(method = "emitGizmos", at = @At("HEAD"))
    private void darkbot$again(Frustum frustum, double x, double y, double z, float partial, CallbackInfo ci) {
        boolean boxes = Hooks.active() && Features.HITBOXES.on();
        if (boxes == darkbot$boxes) return;
        darkbot$boxes = boxes;
        refreshRendererList();
    }
}
