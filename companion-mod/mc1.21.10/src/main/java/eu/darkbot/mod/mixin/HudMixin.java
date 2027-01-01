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
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Gui;
import net.minecraft.client.gui.GuiGraphics;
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
@Mixin(Gui.class)
abstract class HudMixin {
    @Shadow
    @Final
    private Minecraft minecraft;

    @Inject(method = "render", at = @At("HEAD"), cancellable = true)
    private void darkbot$clean(GuiGraphics g, DeltaTracker time, CallbackInfo ci) {
        if (Hooks.hidesHud()) ci.cancel();
    }

    @Inject(method = "render", at = @At("TAIL"))
    private void darkbot$ours(GuiGraphics g, DeltaTracker time, CallbackInfo ci) {
        if (minecraft.options.hideGui || minecraft.getDebugOverlay().showDebugScreen()) return;
        g.nextStratum();
        Hooks.frame(g);
    }

    private static void part(Part part, GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        if (!Hooks.active()) {
            draw.call(g, time);
            return;
        }
        McCanvas c = new McCanvas(g);
        if (!part.begin(c)) return;
        draw.call(g, time);
        part.end(c);
    }

    @WrapMethod(method = "renderBossOverlay")
    private void darkbot$bossBar(GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        part(Features.BOSS_BAR, g, time, draw);
    }

    @WrapMethod(method = "renderScoreboardSidebar")
    private void darkbot$scoreboard(GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        part(Features.SCOREBOARD, g, time, draw);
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
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphics;drawString(Lnet/minecraft/client/gui/Font;Lnet/minecraft/network/chat/Component;IIIZ)V"),
        index = 1)
    private Component darkbot$names(Component line) {
        return Names.clean(line);
    }

    @WrapMethod(method = "renderTitle")
    private void darkbot$title(GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        part(Features.TITLE, g, time, draw);
    }

    @WrapMethod(method = "renderOverlayMessage")
    private void darkbot$actionBar(GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        part(Features.ACTION_BAR, g, time, draw);
    }

    @WrapMethod(method = "renderHotbarAndDecorations")
    private void darkbot$hotbar(GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        part(Features.HOTBAR, g, time, draw);
    }

    @WrapMethod(method = "renderEffects")
    private void darkbot$effects(GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        part(Features.EFFECT_ICONS, g, time, draw);
    }

    @WrapMethod(method = "renderChat")
    private void darkbot$chat(GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        Soft.chat(g, () -> part(Features.CHAT, g, time, draw));
    }

    @WrapMethod(method = "renderCrosshair")
    private void darkbot$crosshair(GuiGraphics g, DeltaTracker time, Operation<Void> draw) {
        if (!Hooks.active() || !Features.CROSSHAIR.on()) draw.call(g, time);
    }

    /** The second picture is the frame around the chosen place. */
    @ModifyArg(
        method = "renderItemHotbar",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphics;blitSprite(Lcom/mojang/blaze3d/pipeline/RenderPipeline;Lnet/minecraft/resources/ResourceLocation;IIII)V", ordinal = 1),
        index = 2)
    private int darkbot$chosen(int x) {
        return Soft.place(x);
    }
}
