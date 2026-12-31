package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import java.util.concurrent.ThreadLocalRandom;
import net.minecraft.client.particle.Particle;
import net.minecraft.client.particle.ParticleEngine;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ParticleEngine.class)
abstract class ParticlesMixin {
    @Inject(method = "add", at = @At("HEAD"), cancellable = true)
    private void darkbot$fewer(Particle one, CallbackInfo ci) {
        if (Hooks.active() && Features.PARTICLES.on() && ThreadLocalRandom.current().nextInt(100) >= Features.PARTICLES.share.get()) ci.cancel();
    }
}
