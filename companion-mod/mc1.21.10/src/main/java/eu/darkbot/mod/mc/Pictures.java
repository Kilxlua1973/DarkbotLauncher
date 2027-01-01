package eu.darkbot.mod.mc;

import com.mojang.blaze3d.platform.NativeImage;
import eu.darkbot.mod.ui.Picture;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.ResourceLocation;

/** Our small pictures as textures of the game, made when they are needed first. */
final class Pictures {
    private static final Map<String, ResourceLocation> KNOWN = new HashMap<>();

    private Pictures() {}

    static ResourceLocation of(Picture p) {
        return KNOWN.computeIfAbsent(p.id(), id -> {
            ResourceLocation made = ResourceLocation.fromNamespaceAndPath("darkbot", "own/" + id);
            NativeImage image = new NativeImage(p.width(), p.height(), false);
            for (int y = 0; y < p.height(); y++) {
                for (int x = 0; x < p.width(); x++) image.setPixel(x, y, p.argb()[y * p.width() + x]);
            }
            Minecraft.getInstance().getTextureManager().register(made, new DynamicTexture(made::toString, image));
            return made;
        });
    }
}
