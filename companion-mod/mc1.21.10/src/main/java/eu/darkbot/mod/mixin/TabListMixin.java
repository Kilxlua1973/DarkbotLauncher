package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.McCanvas;
import eu.darkbot.mod.mc.Names;
import eu.darkbot.mod.mc.Soft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.PlayerTabOverlay;
import net.minecraft.network.chat.Component;
import net.minecraft.world.scores.Objective;
import net.minecraft.world.scores.Scoreboard;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(PlayerTabOverlay.class)
abstract class TabListMixin {
    @ModifyReturnValue(method = "getNameForDisplay", at = @At("RETURN"))
    private Component darkbot$name(Component name) {
        return Names.clean(name);
    }

    @WrapMethod(method = "render")
    private void darkbot$list(GuiGraphics g, int width, Scoreboard scores, Objective shown, Operation<Void> draw) {
        McCanvas c = new McCanvas(g);
        if (!Hooks.active()) {
            draw.call(g, width, scores, shown);
        } else if (Features.TAB_LIST.begin(c)) {
            Soft.list(g, () -> draw.call(g, width, scores, shown));
            Features.TAB_LIST.end(c);
        }
    }
}
