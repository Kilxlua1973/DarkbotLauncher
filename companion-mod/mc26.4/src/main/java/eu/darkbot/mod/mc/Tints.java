package eu.darkbot.mod.mc;

import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.systems.RenderSystem;
import eu.darkbot.mod.Features;
import java.io.IOException;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.feature.ItemFeatureRenderer;
import net.minecraft.client.renderer.texture.TextureContents;
import net.minecraft.client.renderer.texture.TextureProvider2d;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.ResourceManager;
import net.minecraft.util.ARGB;

/** Colours that live in textures of the game: painted again whenever the setting changes. */
final class Tints {
    /** What is painted at the moment, 0: as the game does it. */
    private static int hit;
    private static int glint;

    private Tints() {}

    static void tick() {
        int wantedHit = Features.HIT_COLOUR.on() ? Features.HIT_COLOUR.colour.get() : 0;
        if (wantedHit != hit) hit(wantedHit);
        int wantedGlint = Features.GLINT.on() ? Features.GLINT.colour.get() : 0;
        if (wantedGlint == glint) return;
        glint = wantedGlint;
        for (Identifier id : new Identifier[] {ItemFeatureRenderer.ENCHANTED_GLINT_ITEM, ItemFeatureRenderer.ENCHANTED_GLINT_ARMOR}) {
            Minecraft.getInstance().getTextureManager().registerProvider(id, glint == 0 ? TextureProvider2d.INSTANCE : new Glint());
        }
    }

    /** The upper half of this small picture is laid over whoever is hit. Its alpha says how much of the skin stays. */
    private static void hit(int argb) {
        hit = argb;
        int over = argb == 0 ? 0xB2FF0000 : 255 - (argb >>> 24) << 24 | argb & 0xFFFFFF;
        try (NativeImage image = new NativeImage(16, 16, false)) {
            for (int y = 0; y < 16; y++) {
                for (int x = 0; x < 16; x++) image.setPixel(x, y, y < 8 ? over : ARGB.white((int) ((1 - x / 15f * 0.75f) * 255)));
            }
            image.writeToGpuTexture(RenderSystem.getDevice().createCommandEncoder(), Minecraft.getInstance().gameRenderer.overlayTexture().getTextureView().texture());
        }
    }

    /** The game's own pattern in one colour. Asked again after every reload of the resource packs. */
    private static final class Glint extends TextureProvider2d {
        @Override
        public TextureContents prepareState(ResourceManager resources, Identifier id) throws IOException {
            TextureContents contents = super.prepareState(resources, id);
            NativeImage image = contents.image();
            int colour = glint;
            for (int y = 0; y < image.getHeight(); y++) {
                for (int x = 0; x < image.getWidth(); x++) {
                    int p = image.getPixel(x, y);
                    int light = Math.max(p >> 16 & 255, Math.max(p >> 8 & 255, p & 255)) * (colour >>> 24) / 255;
                    image.setPixel(x, y, p & 0xFF000000 | (colour >> 16 & 255) * light / 255 << 16 | (colour >> 8 & 255) * light / 255 << 8 | (colour & 255) * light / 255);
                }
            }
            return contents;
        }
    }
}
