package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import eu.darkbot.mod.mc.Sky;
import net.minecraft.client.ClientClockManager;
import net.minecraft.core.Holder;
import net.minecraft.world.clock.ClockManager;
import net.minecraft.world.clock.WorldClock;
import net.minecraft.world.clock.WorldClocks;
import net.minecraft.world.timeline.AttributeTrackSampler;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;

/** The time of day as it looks: sun, light and colours follow this clock. What the server counts stays. */
@Mixin(AttributeTrackSampler.class)
abstract class TimeMixin {
    @Shadow
    @Final
    private Holder<WorldClock> clock;

    @Shadow
    @Final
    private ClockManager clockManager;

    @ModifyExpressionValue(method = "applyTimeBased", at = @At(value = "INVOKE", target = "Lnet/minecraft/world/clock/ClockInstance;totalTicks()J"))
    private long darkbot$time(long real) {
        return clockManager instanceof ClientClockManager && clock.is(WorldClocks.OVERWORLD) ? Sky.time(real) : real;
    }
}
