package eu.darkbot.mod.mixin;

import com.mojang.authlib.minecraft.UserApiService;
import com.mojang.authlib.services.signaling.MinecraftServicesSignalingService;
import com.mojang.authlib.services.ProfileResult;
import com.mojang.realmsclient.gui.RealmsDataFetcher;
import java.util.concurrent.CompletableFuture;
import net.minecraft.client.Minecraft;
import net.minecraft.client.User;
import net.minecraft.client.gui.screens.social.PlayerSocialManager;
import net.minecraft.client.gui.screens.social.RemoteFriendListUpdateHandler;
import net.minecraft.client.multiplayer.ProfileKeyPairManager;
import net.minecraft.client.multiplayer.chat.report.ReportingContext;
import net.minecraft.client.telemetry.ClientTelemetryManager;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Mutable;
import org.spongepowered.asm.mixin.gen.Accessor;

/** Everything in the game that belongs to one account. */
@Mixin(Minecraft.class)
public interface MinecraftAccess {
    @Mutable
    @Accessor("user")
    void darkbot$user(User user);

    @Mutable
    @Accessor("profileFuture")
    void darkbot$profile(CompletableFuture<ProfileResult> profile);

    @Mutable
    @Accessor("userApiService")
    void darkbot$userApi(UserApiService api);

    @Mutable
    @Accessor("userPropertiesFuture")
    void darkbot$properties(CompletableFuture<UserApiService.UserProperties> properties);

    @Accessor("remoteFriendListUpdateHandler")
    RemoteFriendListUpdateHandler darkbot$friendUpdates();

    @Mutable
    @Accessor("remoteFriendListUpdateHandler")
    void darkbot$friendUpdates(RemoteFriendListUpdateHandler updates);

    @Mutable
    @Accessor("playerSocialManager")
    void darkbot$social(PlayerSocialManager social);

    @Mutable
    @Accessor("telemetryManager")
    void darkbot$telemetry(ClientTelemetryManager telemetry);

    @Mutable
    @Accessor("profileKeyPairManager")
    void darkbot$keys(ProfileKeyPairManager keys);

    @Accessor("reportingContext")
    void darkbot$reporting(ReportingContext reporting);

    @Accessor("signalingClient")
    MinecraftServicesSignalingService darkbot$signals();

    @Mutable
    @Accessor("signalingClient")
    void darkbot$signals(MinecraftServicesSignalingService signals);

    @Mutable
    @Accessor("realmsDataFetcher")
    void darkbot$realms(RealmsDataFetcher realms);
}
