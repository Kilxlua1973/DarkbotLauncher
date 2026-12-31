package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Connection;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.DisconnectionDetails;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(DisconnectedScreen.class)
abstract class DisconnectedMixin extends Screen {
    @Shadow
    @Final
    private DisconnectionDetails details;

    private Button darkbot$again;

    private DisconnectedMixin(Component title) {
        super(title);
    }

    @Inject(method = "init", at = @At("TAIL"))
    private void darkbot$button(CallbackInfo ci) {
        darkbot$again = Connection.again(details, width, height);
        if (darkbot$again != null) addRenderableWidget(darkbot$again);
    }

    @Override
    public void tick() {
        super.tick();
        if (darkbot$again != null) Connection.count(darkbot$again);
    }

    @Override
    public void removed() {
        super.removed();
        Connection.stop();
    }
}
