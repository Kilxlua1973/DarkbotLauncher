package eu.darkbot.mod.mixin;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.Tips;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.McCanvas;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.LevelLoadingScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(LevelLoadingScreen.class)
abstract class LoadingMixin extends Screen {
    private LoadingMixin(Component title) {
        super(title);
    }

    @Inject(method = "render", at = @At("TAIL"))
    private void darkbot$tip(GuiGraphics g, int mouseX, int mouseY, float partial, CallbackInfo ci) {
        if (!Hooks.active() || !Features.TIPS.on()) return;
        McCanvas c = new McCanvas(g);
        String line = Tips.line(System.currentTimeMillis());
        float w = c.textWidth(line);
        c.fill((width - w) / 2 - 5, height - 28, w + 10, 15, 0xB0000000);
        c.fill((width - w) / 2 - 5, height - 28, 2, 15, Core.theme().accent());
        c.text(line, (width - w) / 2, height - 24, 0xFFF5F1F2, true);
    }
}
