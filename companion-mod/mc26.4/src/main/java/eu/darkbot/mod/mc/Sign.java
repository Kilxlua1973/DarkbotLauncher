package eu.darkbot.mod.mc;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.ui.Badge;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import net.minecraft.network.chat.Component;
import net.minecraft.util.LightCoordsUtil;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.phys.Vec3;

/** Our sign beside the own name. The name gets some space in front, and the picture is drawn there. */
public final class Sign {
    /** A space is four dots wide: room for the picture, one dot before it and two behind. */
    private static final String ROOM = "    ";
    private static Component tag;
    private static Component line;

    private Sign() {}

    private static boolean on() {
        return Hooks.active() && Features.BADGE.on();
    }

    private static Component spaced(Component name) {
        // Made here and not while the world is being drawn.
        Pictures.of(Badge.PICTURE);
        return Component.literal(ROOM).append(name);
    }

    /** The name over the head. */
    public static Component tag(Component name, Entity who) {
        if (name == null || who != Minecraft.getInstance().player) return name;
        tag = on() && Features.BADGE.tag.get() ? Core.guard(Features.BADGE, () -> spaced(name), null) : null;
        return tag != null ? tag : name;
    }

    /** The name in the player list. */
    public static Component line(Component name, PlayerInfo who) {
        Minecraft mc = Minecraft.getInstance();
        if (name == null || mc.player == null || !who.getProfile().id().equals(mc.player.getUUID())) return name;
        line = on() && Features.BADGE.list.get() ? Core.guard(Features.BADGE, () -> spaced(name), null) : null;
        return line != null ? line : name;
    }

    /** The player list has just written this name. Spectators are pale there, and so is the picture. */
    public static void draw(GuiGraphicsExtractor g, Component name, int x, int y, int colour) {
        if (name == null || name != line || !on()) return;
        Core.guard(Features.BADGE, () -> new McCanvas(g).picture(Badge.PICTURE, x + 1, y, Badge.WIDTH, Badge.HEIGHT, colour | 0xFFFFFF));
    }

    /** The game has just handed in this name tag: the picture goes to the same place, in the same way. */
    public static void submit(
            SubmitNodeCollector to, PoseStack pose, Vec3 at, int down, Component name, boolean through, int light, CameraRenderState camera) {
        if (name == null || name != tag || at == null || !on()) return;
        Core.guard(Features.BADGE, () -> {
            float left = -Minecraft.getInstance().font.width(name) / 2f + 1;
            pose.pushPose();
            try {
                pose.translate(at.x, at.y + 0.5, at.z);
                pose.rotate(camera.orientation);
                pose.scale(0.025f, -0.025f, 0.025f);
                var picture = Pictures.of(Badge.PICTURE);
                // Once more pale over the dark ground and through walls, and not at all while sneaking, just like the name. As bars, because
                // those come to the same place as the name: a picture that is seen through walls crashes the game with improved transparency.
                if (through) {
                    for (Badge.Bar b : Badge.BARS) {
                        float x = left + b.x();
                        float y = down + b.y();
                        to.submitTextBackground(pose, x, y, x + b.width(), y + 1, b.argb() & 0x80FFFFFF, Font.DisplayMode.SEE_THROUGH, light);
                    }
                }
                int bright = through ? LightCoordsUtil.lightCoordsWithEmission(light, 2) : light;
                int colour = through ? 0xFFFFFFFF : 0x80FFFFFF;
                to.submitCustomGeometry(pose, RenderTypes.text(picture), (last, out) -> quad(last, out, left, down, colour, bright));
            } finally {
                pose.popPose();
            }
        });
    }

    private static void quad(PoseStack.Pose pose, VertexConsumer out, float x, float y, int argb, int light) {
        corner(pose, out, x, y, 0, 0, argb, light);
        corner(pose, out, x, y, 0, 1, argb, light);
        corner(pose, out, x, y, 1, 1, argb, light);
        corner(pose, out, x, y, 1, 0, argb, light);
    }

    private static void corner(PoseStack.Pose pose, VertexConsumer out, float x, float y, int right, int down, int argb, int light) {
        // A little in front of the dark ground of the tag.
        out.addVertex(pose, x + right * Badge.WIDTH, y + down * Badge.HEIGHT, 0.03f).setColor(argb).setUv(right, down).setLight(light);
    }
}
