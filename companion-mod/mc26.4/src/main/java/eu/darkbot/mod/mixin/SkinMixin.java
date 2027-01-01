package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import eu.darkbot.mod.mc.OwnCape;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.world.entity.player.PlayerSkin;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(AbstractClientPlayer.class)
abstract class SkinMixin {
    @ModifyReturnValue(method = "getSkin", at = @At("RETURN"))
    private PlayerSkin darkbot$cape(PlayerSkin skin) {
        return (Object) this == Minecraft.getInstance().player ? OwnCape.on(skin) : skin;
    }
}
