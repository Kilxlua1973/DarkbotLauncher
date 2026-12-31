package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.entity.Avatar;
import net.minecraft.world.item.ItemStack;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(AvatarRenderer.class)
abstract class AvatarMixin {
    @Inject(
        method = "extractRenderState(Lnet/minecraft/world/entity/Avatar;Lnet/minecraft/client/renderer/entity/state/AvatarRenderState;F)V",
        at = @At("TAIL"))
    private void darkbot$armor(Avatar who, AvatarRenderState state, float partial, CallbackInfo ci) {
        if (!Hooks.active() || !Features.HIDE_ARMOR.on()) return;
        if (Features.HIDE_ARMOR.whose.is("mine") && who != Minecraft.getInstance().player) return;
        state.headEquipment = state.legsEquipment = state.feetEquipment = ItemStack.EMPTY;
        // Wings stay: whoever flies wants to see them.
        if (!state.chestEquipment.has(DataComponents.GLIDER)) state.chestEquipment = ItemStack.EMPTY;
    }

    @ModifyReturnValue(method = "shouldShowName(Lnet/minecraft/world/entity/Avatar;D)Z", at = @At("RETURN"))
    private boolean darkbot$own(boolean shown, Avatar who, double distance) {
        if (shown || !Hooks.active() || !Features.NAME_TAGS.on() || !Features.NAME_TAGS.own.get()) return shown;
        Minecraft mc = Minecraft.getInstance();
        return who == mc.player && !mc.options.getCameraType().isFirstPerson() && mc.gui.screen() == null && !mc.gui.hud.isHidden();
    }
}
