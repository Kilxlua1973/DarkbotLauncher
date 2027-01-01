package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Sky;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.world.level.Level;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;

/** The weather as it looks. Whether it really rains (the trident asks) is still what the server says. */
@Mixin(Level.class)
abstract class LevelMixin {
    @Shadow
    protected float rainLevel;

    @Shadow
    protected float thunderLevel;

    @ModifyReturnValue(method = "getRainLevel", at = @At("RETURN"))
    private float darkbot$rain(float real) {
        return (Object) this instanceof ClientLevel ? Sky.rain(real) : real;
    }

    @ModifyReturnValue(method = "getThunderLevel", at = @At("RETURN"))
    private float darkbot$thunder(float real) {
        return (Object) this instanceof ClientLevel ? Sky.thunder(real) : real;
    }

    @ModifyExpressionValue(method = "isRaining", at = @At(value = "INVOKE", target = "Lnet/minecraft/world/level/Level;getRainLevel(F)F"))
    private float darkbot$realRain(float shown) {
        return (Object) this instanceof ClientLevel && Hooks.active() ? rainLevel : shown;
    }

    @ModifyExpressionValue(method = "isThundering", at = @At(value = "INVOKE", target = "Lnet/minecraft/world/level/Level;getThunderLevel(F)F"))
    private float darkbot$realThunder(float shown) {
        return (Object) this instanceof ClientLevel && Hooks.active() ? thunderLevel * rainLevel : shown;
    }
}
