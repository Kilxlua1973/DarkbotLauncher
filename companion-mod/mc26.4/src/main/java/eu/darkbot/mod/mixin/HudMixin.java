package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.hud.Part;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.McCanvas;
import eu.darkbot.mod.mc.Names;
import eu.darkbot.mod.mc.Soft;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.Hud;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.numbers.BlankFormat;
import net.minecraft.network.chat.numbers.NumberFormat;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyArg;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** What Minecraft shows over the world: moved, bigger, hidden; and ours on top. */
@Mixin(Hud.class)
abstract class HudMixin {
    @Shadow
    @Final
    private Minecraft minecraft;

    @Shadow
    private boolean isHidden;

    @Inject(method = "extractRenderState", at = @At("HEAD"), cancellable = true)
    private void darkbot$clean(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (Hooks.hidesHud()) ci.cancel();
    }

    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void darkbot$ours(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (isHidden || minecraft.gui.hud.getDebugOverlay().showDebugScreen()) return;
        g.nextStratum();
        Hooks.frame(g);
    }

    private static void part(Part part, GuiGraphicsExtractor g, Operation<Void> draw) {
        if (!Hooks.active()) {
            draw.call(g);
            return;
        }
        McCanvas c = new McCanvas(g);
        if (!part.begin(c)) return;
        draw.call(g);
        part.end(c);
    }

    @WrapMethod(method = "extractBossOverlay")
    private void darkbot$bossBar(GuiGraphicsExtractor g, Operation<Void> draw) {
        part(Features.BOSS_BAR, g, draw);
    }

    @WrapMethod(method = "extractScoreboardSidebar")
    private void darkbot$scoreboard(GuiGraphicsExtractor g, Operation<Void> draw) {
        part(Features.SCOREBOARD, g, draw);
    }

    @ModifyExpressionValue(
        method = "displayScoreboardSidebar",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/world/scores/Objective;numberFormatOrDefault(Lnet/minecraft/network/chat/numbers/NumberFormat;)Lnet/minecraft/network/chat/numbers/NumberFormat;"))
    private NumberFormat darkbot$numbers(NumberFormat usual) {
        return Hooks.active() && Features.SCOREBOARD.on() && !Features.SCOREBOARD.numbers.get() ? BlankFormat.INSTANCE : usual;
    }

    /** Many servers write their address here. */
    @ModifyArg(
        method = "displayScoreboardSidebar",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;text(Lnet/minecraft/client/gui/Font;Lnet/minecraft/network/chat/Component;IIIZ)V"),
        index = 1)
    private Component darkbot$names(Component line) {
        return Names.clean(line);
    }

    @WrapMethod(method = "extractTitle")
    private void darkbot$title(GuiGraphicsExtractor g, Operation<Void> draw) {
        part(Features.TITLE, g, draw);
    }

    @WrapMethod(method = "extractOverlayMessage")
    private void darkbot$actionBar(GuiGraphicsExtractor g, Operation<Void> draw) {
        part(Features.ACTION_BAR, g, draw);
    }

    @WrapMethod(method = "extractHotbarAndDecorations")
    private void darkbot$hotbar(GuiGraphicsExtractor g, Operation<Void> draw) {
        part(Features.HOTBAR, g, draw);
    }

    @WrapMethod(method = "extractEffects")
    private void darkbot$effects(GuiGraphicsExtractor g, Operation<Void> draw) {
        part(Features.EFFECT_ICONS, g, draw);
    }

    @WrapMethod(method = "extractChat")
    private void darkbot$chat(GuiGraphicsExtractor g, Operation<Void> draw) {
        Soft.chat(g, () -> part(Features.CHAT, g, draw));
    }

    @WrapMethod(method = "extractCrosshair")
    private void darkbot$crosshair(GuiGraphicsExtractor g, Operation<Void> draw) {
        if (!Hooks.active() || !Features.CROSSHAIR.on()) draw.call(g);
    }

    /** The second picture is the frame around the chosen place. */
    @ModifyArg(
        method = "extractItemHotbar",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;blitSprite(Lnet/minecraft/client/gui/GuiPipeline;Lnet/minecraft/resources/Identifier;IIII)V", ordinal = 1),
        index = 2)
    private int darkbot$chosen(int x) {
        return Soft.place(x);
    }
}
