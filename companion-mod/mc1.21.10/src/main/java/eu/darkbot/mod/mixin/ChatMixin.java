package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Names;
import eu.darkbot.mod.mc.Soft;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import net.minecraft.ChatFormatting;
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ChatComponent.class)
abstract class ChatMixin {
    private static final DateTimeFormatter TIME = DateTimeFormatter.ofPattern("HH:mm");

    @ModifyVariable(method = "addMessage(Lnet/minecraft/network/chat/Component;Lnet/minecraft/network/chat/MessageSignature;Lnet/minecraft/client/GuiMessageTag;)V", at = @At("HEAD"), argsOnly = true)
    private Component darkbot$line(Component text) {
        if (!Hooks.active()) return text;
        Component clean = Names.clean(text);
        if (!Features.CHAT.on() || !Features.CHAT.time.get()) return clean;
        return Component.empty().append(Component.literal(LocalTime.now().format(TIME) + " ").withStyle(ChatFormatting.DARK_GRAY)).append(clean);
    }

    @ModifyExpressionValue(method = {"addMessageToQueue", "addMessageToDisplayQueue"}, at = @At(value = "CONSTANT", args = "intValue=100"))
    private int darkbot$history(int usual) {
        return Hooks.active() && Features.CHAT.on() ? Math.max(usual, Features.CHAT.history.get().intValue()) : usual;
    }

    /** The second number the game asks for here: how dark it is behind the lines. */
    @ModifyExpressionValue(
        method = "render",
        at = @At(value = "INVOKE", target = "Ljava/lang/Double;floatValue()F", ordinal = 1))
    private float darkbot$clear(float dark) {
        return Hooks.active() && Features.CHAT.on() && Features.CHAT.clear.get() ? 0 : dark;
    }

    /** How many lines the newest message has. All of them are counted anew too when the width changes: that is no new message. */
    private int darkbot$lines;

    @Shadow
    protected abstract int getLineHeight();

    @Shadow
    public abstract double getScale();

    @Inject(method = "addMessage(Lnet/minecraft/network/chat/Component;Lnet/minecraft/network/chat/MessageSignature;Lnet/minecraft/client/GuiMessageTag;)V", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/components/ChatComponent;addMessageToDisplayQueue(Lnet/minecraft/client/GuiMessage;)V"))
    private void darkbot$new(CallbackInfo ci) {
        darkbot$lines = 0;
    }

    @Inject(method = "addMessageToDisplayQueue", at = @At(value = "INVOKE", target = "Ljava/util/List;add(ILjava/lang/Object;)V"))
    private void darkbot$count(CallbackInfo ci) {
        darkbot$lines++;
    }

    @Inject(method = "addMessage(Lnet/minecraft/network/chat/Component;Lnet/minecraft/network/chat/MessageSignature;Lnet/minecraft/client/GuiMessageTag;)V", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/components/ChatComponent;addMessageToDisplayQueue(Lnet/minecraft/client/GuiMessage;)V", shift = At.Shift.AFTER))
    private void darkbot$rise(CallbackInfo ci) {
        Soft.said(darkbot$lines * getLineHeight() * getScale());
    }
}
