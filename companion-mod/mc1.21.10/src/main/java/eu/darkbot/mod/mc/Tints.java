package eu.darkbot.mod.mc;

import com.mojang.blaze3d.platform.NativeImage;
import eu.darkbot.mod.Features;
import java.io.IOException;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.client.renderer.texture.OverlayTexture;
import net.minecraft.client.renderer.texture.SimpleTexture;
import net.minecraft.client.renderer.texture.TextureContents;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.server.packs.resources.ResourceManager;

/** Colours that live in textures of the game: painted again whenever the setting changes. */
public final class Tints {
    /** What is painted at the moment, 0: as the game does it. */
    private static int hit;
    private static int glint;
    private static OverlayTexture overlay;
    private static boolean painting;

    private Tints() {}

    /** Whoever is hit gets another colour: a second small picture beside the one of the game. */
    static void hit() {
        int wanted = Features.HIT_COLOUR.on() ? Features.HIT_COLOUR.colour.get() : 0;
        if (wanted == hit) return;
        hit = wanted;
        OverlayTexture old = overlay;
        overlay = null;
        if (hit != 0) {
            painting = true;
            try {
                overlay = new OverlayTexture();
            } finally {
                painting = false;
            }
        }
        if (old != null) old.close();
    }

    /** The colour for a picture that is being made. Its alpha says how much of the skin stays. */
    public static int hitColour(int games) {
        return painting ? 255 - (hit >>> 24) << 24 | hit & 0xFFFFFF : games;
    }

    public static OverlayTexture overlay(OverlayTexture games) {
        return overlay == null || !Hooks.active() || !Features.HIT_COLOUR.on() ? games : overlay;
    }

    static void glint() {
        int wantedGlint = Features.GLINT.on() ? Features.GLINT.colour.get() : 0;
        if (wantedGlint == glint) return;
        glint = wantedGlint;
        for (ResourceLocation id : new ResourceLocation[] {ItemRenderer.ENCHANTED_GLINT_ITEM, ItemRenderer.ENCHANTED_GLINT_ARMOR}) {
            Minecraft.getInstance().getTextureManager().registerAndLoad(id, glint == 0 ? new SimpleTexture(id) : new Glint(id));
        }
    }

    /** The game's own pattern in one colour. Asked again after every reload of the resource packs. */
    private static final class Glint extends SimpleTexture {
        Glint(ResourceLocation id) {
            super(id);
        }

        @Override
        public TextureContents loadContents(ResourceManager resources) throws IOException {
            TextureContents contents = super.loadContents(resources);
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
