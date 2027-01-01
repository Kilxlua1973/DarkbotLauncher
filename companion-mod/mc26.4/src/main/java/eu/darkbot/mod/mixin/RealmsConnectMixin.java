package eu.darkbot.mod.mixin;

import com.mojang.realmsclient.dto.RealmsServer;
import eu.darkbot.mod.mc.Connection;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.realms.RealmsConnect;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(RealmsConnect.class)
abstract class RealmsConnectMixin {
    @Inject(method = "connect", at = @At("HEAD"))
    private void darkbot$where(RealmsServer server, ServerAddress address, CallbackInfo ci) {
        Connection.toRealm(server.id);
    }
}
