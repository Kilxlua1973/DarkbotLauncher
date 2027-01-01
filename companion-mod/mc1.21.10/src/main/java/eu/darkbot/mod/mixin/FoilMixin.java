package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import net.minecraft.client.renderer.item.BlockModelWrapper;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.alchemy.PotionContents;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(BlockModelWrapper.class)
abstract class FoilMixin {
    @WrapOperation(method = "update", at = @At(value = "INVOKE", target = "Lnet/minecraft/world/item/ItemStack;hasFoil()Z"))
    private boolean darkbot$shiny(ItemStack stack, Operation<Boolean> asked) {
        if (asked.call(stack)) return true;
        if (!Hooks.active() || !Features.SHINY_POTIONS.on()) return false;
        PotionContents inside = stack.get(DataComponents.POTION_CONTENTS);
        return inside != null && inside.hasEffects();
    }
}
