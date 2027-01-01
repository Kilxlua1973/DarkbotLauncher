package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import eu.darkbot.mod.mc.Soft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.model.BannerFlagModel;
import net.minecraft.client.model.BookModel;
import net.minecraft.client.renderer.entity.state.EntityRenderState;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.world.item.DyeColor;
import net.minecraft.world.level.block.entity.BannerPatternLayers;
import org.joml.Quaternionf;
import org.joml.Vector3f;
import org.spongepowered.asm.mixin.Mixin;

@Mixin(GuiGraphics.class)
abstract class ModelsMixin {
    @WrapMethod(method = "submitEntityRenderState")
    private void darkbot$figure(EntityRenderState who, float size, Vector3f at, Quaternionf turn, Quaternionf camera, int x, int y, int right, int bottom, Operation<Void> draw) {
        draw.call(who, Soft.size(size), at, turn, camera, Soft.x(x), Soft.y(y), Soft.x(right), Soft.y(bottom));
    }

    @WrapMethod(method = "submitBookModelRenderState")
    private void darkbot$book(BookModel book, ResourceLocation picture, float size, float open, float flip, int x, int y, int right, int bottom, Operation<Void> draw) {
        draw.call(book, picture, Soft.size(size), open, flip, Soft.x(x), Soft.y(y), Soft.x(right), Soft.y(bottom));
    }

    @WrapMethod(method = "submitBannerPatternRenderState")
    private void darkbot$banner(BannerFlagModel flag, DyeColor ground, BannerPatternLayers layers, int x, int y, int right, int bottom, Operation<Void> draw) {
        draw.call(flag, ground, layers, Soft.x(x), Soft.y(y), Soft.x(right), Soft.y(bottom));
    }
}
