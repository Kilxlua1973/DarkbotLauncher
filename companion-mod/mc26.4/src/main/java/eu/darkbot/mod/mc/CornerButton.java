package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.ui.Icons;
import eu.darkbot.mod.ui.Theme;
import java.util.function.Supplier;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** One of our buttons on a window of the game: a picture or a face, and a word. */
public final class CornerButton extends AbstractWidget {
    private final String icon;
    private final Supplier<String> label;
    private final Runnable click;

    /** `icon` null: the face of whoever plays. */
    CornerButton(int x, int y, String icon, Supplier<String> label, Runnable click) {
        super(x, y, 100, 20, Component.literal(label.get()));
        this.icon = icon;
        this.label = label;
        this.click = click;
    }

    @Override
    protected void extractWidgetRenderState(GuiGraphicsExtractor g) {
        String text = label.get();
        setWidth(28 + Minecraft.getInstance().font.width(text));
        Theme t = Core.theme();
        McCanvas c = new McCanvas(g);
        c.fill(getX(), getY(), width, height, t.panel());
        c.frame(getX(), getY(), width, height, isHighlighted() ? t.accent() : t.line());
        if (icon == null) c.face(Core.game().accountId(), getX() + 4, getY() + 4, 12);
        else c.picture(Icons.of(icon), getX() + 4, getY() + 4, 12, 12, t.accent());
        c.text(text, getX() + 21, getY() + 6, t.text(), false);
        handleCursor(g);
    }

    @Override
    public void onClick(MouseButtonEvent e, boolean twice) {
        click.run();
    }

    @Override
    public boolean keyPressed(KeyEvent e) {
        InputWithModifiers key = e;
        if (!isActive() || !isVisible() || !key.isSelection()) return false;
        playDownSound(Minecraft.getInstance().getSoundManager());
        click.run();
        return true;
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput out) {
        defaultButtonNarrationText(out);
    }
}
