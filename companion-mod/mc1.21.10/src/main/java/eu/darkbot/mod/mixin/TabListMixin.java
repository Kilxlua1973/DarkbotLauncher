package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.McCanvas;
import eu.darkbot.mod.mc.Names;
import eu.darkbot.mod.mc.Sign;
import eu.darkbot.mod.mc.Soft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.PlayerTabOverlay;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.network.chat.Component;
import net.minecraft.world.scores.Objective;
import net.minecraft.world.scores.Scoreboard;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(PlayerTabOverlay.class)
abstract class TabListMixin {
    @ModifyReturnValue(method = "getNameForDisplay", at = @At("RETURN"))
    private Component darkbot$name(Component name, PlayerInfo who) {
        return Sign.line(Names.clean(name), who);
    }

    @WrapOperation(
        method = "render",
        at = @At(
            value = "INVOKE",
            target = "Lnet/minecraft/client/gui/GuiGraphics;drawString(Lnet/minecraft/client/gui/Font;Lnet/minecraft/network/chat/Component;III)V"))
    private void darkbot$sign(GuiGraphics g, Font font, Component name, int x, int y, int colour, Operation<Void> draw) {
        draw.call(g, font, name, x, y, colour);
        Sign.draw(g, name, x, y, colour);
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
