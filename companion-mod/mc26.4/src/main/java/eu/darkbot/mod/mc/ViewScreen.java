package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Keys;
import eu.darkbot.mod.ui.Ui;
import eu.darkbot.mod.ui.View;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** A window of the game that shows one of our views. */
public final class ViewScreen extends Screen {
    private final View view;
    /** Where Esc leads back to, null: into the game. */
    private final Screen before;
    private final Ui ui;
    private boolean writing;

    ViewScreen(View view, Screen before) {
        super(Component.literal("DarkBot"));
        this.view = view;
        this.before = before;
        ui = new Ui(Core.game());
    }

    Screen before() {
        return before;
    }

    @Override
    public void extractBackground(GuiGraphicsExtractor g) {
        if (minecraft.level == null) extractPanorama(g);
        extractBlurredBackground(g);
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor g) {
        McCanvas c = new McCanvas(g);
        view.behind(c);
        double x = minecraft.mouseHandler.getScaledXPos(minecraft.getWindow());
        double y = minecraft.mouseHandler.getScaledYPos(minecraft.getWindow());
        ui.begin(c, Core.theme(), x, y);
        view.draw(ui);
        ui.end();
        // The game only sends letters to those who asked for them.
        if (writing != ui.writing()) {
            writing = !writing;
            if (writing) minecraft.textInputManager().startTextInput(this);
            else minecraft.textInputManager().stopTextInput(this);
        }
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent e, boolean twice) {
        ui.moved(e.x(), e.y());
        return ui.pressed(Codes.ofButton(e.button()));
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent e) {
        ui.released();
        return true;
    }

    @Override
    public void mouseMoved(double x, double y) {
        ui.moved(x, y);
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent e, double dx, double dy) {
        ui.moved(e.x(), e.y());
        return true;
    }

    @Override
    public boolean mouseScrolled(double x, double y, double sideways, double by) {
        return ui.scrolled(by) || view.scrolled(ui, by);
    }

    @Override
    public boolean keyPressed(KeyEvent e) {
        int code = Codes.ofKey(e.key());
        if (code == Keys.NONE) return false;
        if (ui.key(code, e.hasControlDown()) || (!e.repeat() && view.key(ui, code))) return true;
        if (code != Keys.ESCAPE) return false;
        onClose();
        return true;
    }

    @Override
    public boolean charTyped(CharacterEvent e) {
        return ui.typed(e.codepointAsString());
    }

    @Override
    public void onClose() {
        minecraft.gui.setScreen(before);
    }

    @Override
    public void removed() {
        view.closed();
        if (writing) minecraft.textInputManager().stopTextInput(this);
        writing = false;
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
