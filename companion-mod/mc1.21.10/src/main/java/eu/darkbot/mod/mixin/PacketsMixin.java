package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.network.protocol.game.ClientboundPlayerCombatKillPacket;
import net.minecraft.network.protocol.game.ClientboundSetTimePacket;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ClientPacketListener.class)
abstract class PacketsMixin {
    /** The server says once a second what time it is; how punctual it is shows how well it runs. */
    @Inject(method = "handleSetTime", at = @At("TAIL"))
    private void darkbot$time(ClientboundSetTimePacket packet, CallbackInfo ci) {
        if (Hooks.active()) Core.tracker().timePacket(System.currentTimeMillis());
    }

    @Inject(method = "handlePlayerCombatKill", at = @At("TAIL"))
    private void darkbot$died(ClientboundPlayerCombatKillPacket packet, CallbackInfo ci) {
        Minecraft mc = Minecraft.getInstance();
        if (Hooks.active() && mc.player != null && packet.playerId() == mc.player.getId()) Core.died();
    }
}
