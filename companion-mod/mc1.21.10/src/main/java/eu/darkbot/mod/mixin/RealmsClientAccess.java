package eu.darkbot.mod.mixin;

import com.mojang.realmsclient.client.RealmsClient;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** Realms keeps the account of the first use. */
@Mixin(value = RealmsClient.class, remap = false)
public interface RealmsClientAccess {
    @Accessor("realmsClientInstance")
    static void darkbot$instance(RealmsClient none) {
        throw new AssertionError();
    }
}
