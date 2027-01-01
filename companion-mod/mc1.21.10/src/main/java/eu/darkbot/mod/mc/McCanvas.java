package eu.darkbot.mod.mc;

import eu.darkbot.mod.ui.OpenCanvas;
import eu.darkbot.mod.ui.Picture;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.PlayerFaceRenderer;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.ResolvableProfile;

/** Draws with the means of the game. Made anew for every frame. */
public final class McCanvas extends OpenCanvas {
    private static final Map<String, ResolvableProfile> FACES = new HashMap<>();
    private final GuiGraphics g;
    private final Font font = Minecraft.getInstance().font;

    public McCanvas(GuiGraphics g) {
        this.g = g;
    }

    @Override
    public int width() {
        return g.guiWidth();
    }

    @Override
    public int height() {
        return g.guiHeight();
    }

    @Override
    public int pixels() {
        return Minecraft.getInstance().getWindow().getGuiScale();
    }

    private static boolean whole(float v) {
        return v == Math.rint(v);
    }

    @Override
    public void fill(float x, float y, float w, float h, int argb) {
        if (w <= 0 || h <= 0 || argb >>> 24 == 0) return;
        if (whole(x) && whole(y) && whole(w) && whole(h)) {
            g.fill((int) x, (int) y, (int) (x + w), (int) (y + h), argb);
            return;
        }
        g.pose().pushMatrix();
        g.pose().translate(x, y);
        g.pose().scale(w, h);
        g.fill(0, 0, 1, 1, argb);
        g.pose().popMatrix();
    }

    @Override
    public void text(String s, float x, float y, int argb, boolean shadow) {
        if (s.isEmpty() || argb >>> 24 == 0) return;
        if (whole(x) && whole(y)) {
            g.drawString(font, s, (int) x, (int) y, argb, shadow);
            return;
        }
        g.pose().pushMatrix();
        g.pose().translate(x, y);
        g.drawString(font, s, 0, 0, argb, shadow);
        g.pose().popMatrix();
    }

    @Override
    public int textWidth(String s) {
        return font.width(s);
    }

    @Override
    protected void opened() {
        g.pose().pushMatrix();
    }

    @Override
    protected void closed() {
        g.pose().popMatrix();
    }

    @Override
    public void move(float x, float y) {
        g.pose().translate(x, y);
    }

    @Override
    public void scale(float factor) {
        g.pose().scale(factor, factor);
    }

    @Override
    protected void clipped(float x, float y, float w, float h) {
        g.enableScissor((int) Math.floor(x), (int) Math.floor(y), (int) Math.ceil(x + w), (int) Math.ceil(y + h));
    }

    @Override
    protected void unclipped() {
        g.disableScissor();
    }

    @Override
    public void item(Object stack, float x, float y) {
        if (!(stack instanceof ItemStack item) || item.isEmpty()) return;
        g.pose().pushMatrix();
        g.pose().translate(x, y);
        g.renderItem(item, 0, 0);
        g.renderItemDecorations(font, item, 0, 0);
        g.pose().popMatrix();
    }

    @Override
    public void sprite(Object sprite, float x, float y, float size) {
        if (!(sprite instanceof ResourceLocation id)) return;
        g.pose().pushMatrix();
        g.pose().translate(x, y);
        g.pose().scale(size / 18, size / 18);
        g.blitSprite(RenderPipelines.GUI_TEXTURED, id, 0, 0, 18, 18);
        g.pose().popMatrix();
    }

    @Override
    public void picture(Picture p, float x, float y, float w, float h, int tint) {
        g.pose().pushMatrix();
        g.pose().translate(x, y);
        g.pose().scale(w / p.width(), h / p.height());
        g.blit(RenderPipelines.GUI_TEXTURED, Pictures.of(p), 0, 0, 0, 0, p.width(), p.height(), p.width(), p.height(), tint);
        g.pose().popMatrix();
    }

    @Override
    public void face(String uuid, float x, float y, float size) {
        ResolvableProfile profile = FACES.computeIfAbsent(uuid, id -> ResolvableProfile.createUnresolved(uuid(id)));
        g.pose().pushMatrix();
        g.pose().translate(x, y);
        PlayerFaceRenderer.draw(g, Minecraft.getInstance().playerSkinRenderCache().getOrDefault(profile).playerSkin(), 0, 0, Math.round(size));
        g.pose().popMatrix();
    }

    /** With or without dashes. */
    static UUID uuid(String s) {
        String hex = s.replace("-", "");
        return hex.length() != 32 ? new UUID(0, 0) : new UUID(Long.parseUnsignedLong(hex.substring(0, 16), 16), Long.parseUnsignedLong(hex.substring(16), 16));
    }
}
