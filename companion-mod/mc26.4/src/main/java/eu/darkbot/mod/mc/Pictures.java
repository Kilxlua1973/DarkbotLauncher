package eu.darkbot.mod.mc;

import com.mojang.blaze3d.platform.NativeImage;
import eu.darkbot.mod.ui.Picture;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.MipmapStrategy;
import net.minecraft.client.renderer.texture.TextureContents;
import net.minecraft.client.renderer.texture.TextureProvider;
import net.minecraft.client.renderer.texture.TextureProvider2d;
import net.minecraft.client.renderer.texture.TextureResources;
import net.minecraft.client.resources.metadata.texture.TextureMetadataSection;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.ResourceManager;

/** Our small pictures as textures of the game, made when they are needed first. */
final class Pictures {
    private static final Map<String, Identifier> KNOWN = new HashMap<>();

    private Pictures() {}

    static Identifier of(Picture p) {
        return KNOWN.computeIfAbsent(p.id(), id -> {
            Identifier made = Identifier.fromNamespaceAndPath("darkbot", "own/" + id);
            Minecraft.getInstance().getTextureManager().registerProvider(made, new Own(p));
            return made;
        });
    }

    /** Asked again after every reload of the resource packs. */
    private record Own(Picture picture) implements TextureProvider<TextureContents, TextureResources> {
        @Override
        public TextureContents prepareState(ResourceManager resources, Identifier id) {
            NativeImage image = new NativeImage(picture.width(), picture.height(), false);
            for (int y = 0; y < picture.height(); y++) {
                for (int x = 0; x < picture.width(); x++) image.setPixel(x, y, picture.argb()[y * picture.width() + x]);
            }
            return new TextureContents(image, new TextureMetadataSection(false, true, MipmapStrategy.AUTO, 0));
        }

        @Override
        public TextureContents missingState() {
            return TextureContents.createMissing();
        }

        @Override
        public TextureResources createTexture(TextureContents contents, Identifier id) {
            return TextureProvider2d.INSTANCE.createTexture(contents, id);
        }

        @Override
        public void dumpContents(Identifier id, Path folder, TextureResources texture) {
            TextureProvider2d.INSTANCE.dumpContents(id, folder, texture);
        }

        @Override
        public void releaseTexture(TextureResources texture) {
            TextureProvider2d.INSTANCE.releaseTexture(texture);
        }
    }
}
