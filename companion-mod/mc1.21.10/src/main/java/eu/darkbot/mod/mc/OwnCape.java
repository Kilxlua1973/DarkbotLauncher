package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.link.Launcher;
import eu.darkbot.mod.ui.Capes;
import eu.darkbot.mod.ui.Picture;
import java.util.Locale;
import java.util.Objects;
import java.util.concurrent.CompletableFuture;
import net.minecraft.Util;
import net.minecraft.core.ClientAsset;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.world.entity.player.PlayerSkin;

/** The cape the player chose in the launcher, on their own figure and only on this computer. Everybody else sees what the account wears. */
public final class OwnCape {
    private static final ClientAsset.Texture WINGS = new ClientAsset.ResourceTexture(
        ResourceLocation.fromNamespaceAndPath("darkbot", "own/wings"), ResourceLocation.withDefaultNamespace("textures/entity/equipment/wings/elytra.png"));

    private static Launcher.Cape cape;
    private static CompletableFuture<Picture> loading;
    private static ClientAsset.Texture texture;
    private static boolean wings;
    private static PlayerSkin before;
    private static PlayerSkin after;

    private OwnCape() {}

    public static PlayerSkin on(PlayerSkin skin) {
        if (!Hooks.active() || !Core.config().on()) return skin;
        Launcher.Cape now = Core.launcher().cape();
        if (!Objects.equals(now, cape)) put(now);
        if (loading != null && loading.isDone()) ready(loading.isCompletedExceptionally() ? null : loading.join());
        if (texture == null) return skin;
        if (skin != before) {
            before = skin;
            after = new PlayerSkin(skin.body(), texture, elytra(skin), skin.model(), skin.secure());
        }
        return after;
    }

    /** Without wings in the picture they stay as they were: an empty place in it would make them invisible. */
    private static ClientAsset.Texture elytra(PlayerSkin skin) {
        if (wings) return texture;
        if (skin.elytra() != null) return skin.elytra();
        return skin.cape() != null ? skin.cape() : WINGS;
    }

    /** Read beside the game: a large one would stop it for a moment. */
    private static void put(Launcher.Cape now) {
        cape = now;
        texture = null;
        before = null;
        loading = now == null ? null : CompletableFuture.supplyAsync(() -> McGame.picture("cape/whole/" + now.id().toLowerCase(Locale.ROOT), now.file()), Util.nonCriticalIoPool());
    }

    private static void ready(Picture picture) {
        loading = null;
        if (!Capes.fits(picture)) return;
        wings = Capes.wings(picture);
        ResourceLocation id = Pictures.of(picture);
        texture = new ClientAsset.ResourceTexture(id, id);
    }
}
