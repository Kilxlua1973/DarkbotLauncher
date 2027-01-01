package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.gui.components.debug.DebugScreenEntries;
import net.minecraft.client.gui.components.debug.DebugScreenEntryList;
import net.minecraft.resources.ResourceLocation;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(DebugScreenEntryList.class)
abstract class DebugEntriesMixin {
    /** The boxes around the figures, as with F3 + B. */
    @ModifyReturnValue(method = "isCurrentlyEnabled", at = @At("RETURN"))
    private boolean darkbot$hitboxes(boolean enabled, ResourceLocation key) {
        return enabled || DebugScreenEntries.ENTITY_HITBOXES.equals(key) && Hooks.active() && Features.HITBOXES.on();
    }
}
