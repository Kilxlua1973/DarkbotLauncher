package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Sky;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.Holder;
import net.minecraft.core.RegistryAccess;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.dimension.DimensionType;
import net.minecraft.world.level.storage.WritableLevelData;
import org.spongepowered.asm.mixin.Mixin;

/** The time of day as it looks: sun, light and colours follow this. What the server counts stays. */
@Mixin(ClientLevel.class)
abstract class ClientLevelMixin extends Level {
    private ClientLevelMixin(
        WritableLevelData data, ResourceKey<Level> dimension, RegistryAccess registries, Holder<DimensionType> type, boolean client, boolean debug,
        long seed, int updates) {
        super(data, dimension, registries, type, client, debug, seed, updates);
    }

    @Override
    public float getTimeOfDay(float partial) {
        return dimensionType().timeOfDay(Sky.time(dayTime()));
    }
}
