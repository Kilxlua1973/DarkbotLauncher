package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Names;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import net.minecraft.ChatFormatting;
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Constant;
import org.spongepowered.asm.mixin.injection.ModifyConstant;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

@Mixin(ChatComponent.class)
abstract class ChatMixin {
    private static final DateTimeFormatter TIME = DateTimeFormatter.ofPattern("HH:mm");

    @ModifyVariable(method = "addMessage", at = @At("HEAD"), argsOnly = true)
    private Component darkbot$line(Component text) {
        if (!Hooks.active()) return text;
        Component clean = Names.clean(text);
        if (!Features.CHAT.on() || !Features.CHAT.time.get()) return clean;
        return Component.empty().append(Component.literal(LocalTime.now().format(TIME) + " ").withStyle(ChatFormatting.DARK_GRAY)).append(clean);
    }

    @ModifyConstant(method = {"addMessageToQueue", "addMessageToDisplayQueue"}, constant = @Constant(intValue = 100))
    private int darkbot$history(int usual) {
        return Hooks.active() && Features.CHAT.on() ? Math.max(usual, Features.CHAT.history.get().intValue()) : usual;
    }

    /** The second number the game asks for here: how dark it is behind the lines. */
    @ModifyExpressionValue(
        method = "extractRenderState(Lnet/minecraft/client/gui/components/ChatComponent$ChatGraphicsAccess;IILnet/minecraft/client/gui/components/ChatComponent$DisplayMode;)V",
        at = @At(value = "INVOKE", target = "Ljava/lang/Double;floatValue()F", ordinal = 1))
    private float darkbot$clear(float dark) {
        return Hooks.active() && Features.CHAT.on() && Features.CHAT.clear.get() ? 0 : dark;
    }
}
