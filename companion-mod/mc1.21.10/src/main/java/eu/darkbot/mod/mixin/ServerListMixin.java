package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Corner;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** The list of servers: whoever wants to play as somebody else can change that here. */
@Mixin(JoinMultiplayerScreen.class)
abstract class ServerListMixin extends Screen {
    private ServerListMixin(Component title) {
        super(title);
    }

    @Inject(method = "init", at = @At("TAIL"))
    private void darkbot$corner(CallbackInfo ci) {
        Corner.servers().forEach(this::addRenderableWidget);
    }
}
