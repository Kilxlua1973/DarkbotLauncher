package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Corner;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** The pause menu: the way to our menu and to the displays. */
@Mixin(PauseScreen.class)
abstract class PauseMixin extends Screen {
    private PauseMixin(Component title) {
        super(title);
    }

    @Inject(method = "init", at = @At("TAIL"))
    private void darkbot$corner(CallbackInfo ci) {
        if (!((PauseScreen) (Object) this).showsPauseMenu()) return;
        Corner.pause().forEach(this::addRenderableWidget);
    }
}
