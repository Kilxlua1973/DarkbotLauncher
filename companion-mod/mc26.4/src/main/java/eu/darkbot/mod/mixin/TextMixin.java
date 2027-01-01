package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Names;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.util.FormattedCharSequence;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** All text on the screen comes along here. */
@Mixin(GuiGraphicsExtractor.class)
abstract class TextMixin {
    @ModifyVariable(
        method = "text(Lnet/minecraft/client/gui/Font;Lnet/minecraft/util/FormattedCharSequence;IIIZ)V",
        at = @At("HEAD"),
        argsOnly = true)
    private FormattedCharSequence darkbot$hide(FormattedCharSequence text) {
        return Names.clean(text);
    }
}
