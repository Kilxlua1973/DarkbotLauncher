package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.multiplayer.MultiPlayerGameMode;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.player.Player;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(MultiPlayerGameMode.class)
abstract class GameModeMixin {
    @Inject(method = "attack", at = @At("HEAD"))
    private void darkbot$hit(Player player, Entity target, CallbackInfo ci) {
        if (!Hooks.active() || !(target instanceof LivingEntity)) return;
        Core.tracker().hit(Math.sqrt(target.getBoundingBox().distanceToSqr(player.getEyePosition())), System.currentTimeMillis());
    }
}
