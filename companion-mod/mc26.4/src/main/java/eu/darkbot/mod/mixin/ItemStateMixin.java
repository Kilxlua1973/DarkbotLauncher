package eu.darkbot.mod.mixin;

import eu.darkbot.mod.mc.Lying;
import net.minecraft.client.renderer.entity.state.ItemEntityRenderState;
import org.spongepowered.asm.mixin.Mixin;

@Mixin(ItemEntityRenderState.class)
abstract class ItemStateMixin implements Lying {
    private boolean darkbot$lies;

    @Override
    public boolean darkbot$lies() {
        return darkbot$lies;
    }

    @Override
    public void darkbot$lies(boolean yes) {
        darkbot$lies = yes;
    }
}
