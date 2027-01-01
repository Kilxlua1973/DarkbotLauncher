package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.Minecraft;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.entity.LivingEntity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(LivingEntity.class)
abstract class LivingEntityMixin {
    private boolean darkbot$isMe() {
        return Hooks.active() && (Object) this == Minecraft.getInstance().player;
    }

    @Inject(method = "handleDamageEvent", at = @At("HEAD"))
    private void darkbot$hurt(DamageSource source, CallbackInfo ci) {
        if (darkbot$isMe()) Core.tracker().hurt(System.currentTimeMillis());
    }

    @Inject(method = "jumpFromGround", at = @At("HEAD"))
    private void darkbot$jump(CallbackInfo ci) {
        if (darkbot$isMe()) Core.tracker().jump(System.currentTimeMillis());
    }
}
