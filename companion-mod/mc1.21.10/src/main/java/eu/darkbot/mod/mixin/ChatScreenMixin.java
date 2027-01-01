package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.People;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ChatScreen;
import net.minecraft.client.input.MouseButtonEvent;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(ChatScreen.class)
abstract class ChatScreenMixin {
    @Inject(method = "mouseClicked", at = @At("HEAD"), cancellable = true)
    private void darkbot$who(MouseButtonEvent e, boolean twice, CallbackInfoReturnable<Boolean> ci) {
        if (!Hooks.active() || !Features.PLAYER_MENU.on() || e.button() != 1) return;
        if (People.open(Minecraft.getInstance().gui.getChat().getClickedComponentStyleAt(e.x(), e.y()))) ci.setReturnValue(true);
    }
}
