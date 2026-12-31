package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.People;
import net.minecraft.client.gui.ActiveTextCollector;
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.client.gui.screens.ChatScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(ChatScreen.class)
abstract class ChatScreenMixin extends Screen {
    @Shadow
    private ChatComponent.DisplayMode displayMode;

    private ChatScreenMixin(Component title) {
        super(title);
    }

    @Inject(method = "mouseClicked", at = @At("HEAD"), cancellable = true)
    private void darkbot$who(MouseButtonEvent e, boolean twice, CallbackInfoReturnable<Boolean> ci) {
        if (!Hooks.active() || !Features.PLAYER_MENU.on() || !e.isRightMouse()) return;
        var finder = new ActiveTextCollector.ClickableStyleFinder(font, (int) e.x(), (int) e.y()).includeInsertions(true);
        minecraft.gui.hud.getChat().captureClickableText(finder, minecraft.getWindow().getGuiScaledHeight(), minecraft.gui.hud.getGuiTicks(), displayMode);
        if (People.open(finder.result())) ci.setReturnValue(true);
    }
}
