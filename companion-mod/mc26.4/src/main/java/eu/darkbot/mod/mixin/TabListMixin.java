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
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.PlayerTabOverlay;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(PlayerTabOverlay.class)
abstract class TabListMixin {
    @ModifyReturnValue(method = "getNameForDisplay", at = @At("RETURN"))
    private Component darkbot$name(Component name, PlayerInfo who) {
        return Sign.line(Names.clean(name), who);
    }

    @WrapOperation(
        method = "extractContents",
        at = @At(
            value = "INVOKE",
            target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;text(Lnet/minecraft/client/gui/Font;Lnet/minecraft/network/chat/Component;III)V"))
    private void darkbot$sign(GuiGraphicsExtractor g, Font font, Component name, int x, int y, int colour, Operation<Void> draw) {
        draw.call(g, font, name, x, y, colour);
        Sign.draw(g, name, x, y, colour);
    }

    @WrapMethod(method = "extractRenderState")
    private void darkbot$list(GuiGraphicsExtractor g, Operation<Void> draw) {
        McCanvas c = new McCanvas(g);
        if (!Hooks.active()) {
            draw.call(g);
        } else if (Features.TAB_LIST.begin(c)) {
            Soft.list(g, () -> draw.call(g));
            Features.TAB_LIST.end(c);
        }
    }
}
