package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import org.joml.Matrix3x2f;

/** The soft movements ({@link Features#SMOOTH}) in the game. */
public final class Soft {
    private static final float LIST_TOP = 10;
    /** How things would be drawn without the movement, while a window opens. */
    private static Matrix3x2f still;
    private static float size = 1;
    private static float middle;
    private static float top;

    private Soft() {}

    /** A part of the window `s`, a little smaller and lower as long as it opens. */
    public static void window(GuiGraphicsExtractor g, Screen s, Runnable draw) {
        // Every window is noted: back from the options, the pause menu does not open a second time.
        float open = Hooks.active() ? Core.guard(Features.SMOOTH, () -> Features.SMOOTH.window(System.nanoTime()), 1f) : 1;
        if (open >= 1 || !(s instanceof AbstractContainerScreen<?> || s instanceof PauseScreen)) {
            draw.run();
            return;
        }
        size = 0.9f + 0.1f * open;
        middle = g.guiWidth() / 2f * (1 - size);
        top = g.guiHeight() / 2f * (1 - size) + 6 * (1 - open);
        still = new Matrix3x2f(g.pose());
        g.pose().pushMatrix();
        try {
            g.pose().translate(middle, top);
            g.pose().scale(size, size);
            draw.run();
        } finally {
            g.pose().popMatrix();
            still = null;
            size = 1;
            middle = 0;
            top = 0;
        }
    }

    /** The figure in the inventory, the book of the enchanting table and the banner of the loom are drawn without regard to the movement: they get their place from here. */
    public static int x(int x) {
        return Math.round(middle + x * size);
    }

    public static int y(int y) {
        return Math.round(top + y * size);
    }

    public static float size(float usual) {
        return usual * size;
    }

    /** The veil behind a window fills the whole picture from the start. */
    public static void veil(GuiGraphicsExtractor g, Runnable draw) {
        if (still == null) {
            draw.run();
            return;
        }
        g.pose().pushMatrix();
        try {
            g.pose().set(still);
            draw.run();
        } finally {
            g.pose().popMatrix();
        }
    }

    public static void chat(GuiGraphicsExtractor g, Runnable draw) {
        float lower = Hooks.active() ? Core.guard(Features.SMOOTH, () -> Features.SMOOTH.chat(System.nanoTime()), 0f) : 0;
        if (lower <= 0) {
            draw.run();
            return;
        }
        g.pose().pushMatrix();
        try {
            g.pose().translate(0, lower);
            draw.run();
        } finally {
            g.pose().popMatrix();
        }
    }

    /** New lines in the chat, so high together. */
    public static void said(double height) {
        if (Hooks.active()) Core.guard(Features.SMOOTH, () -> Features.SMOOTH.said(height, System.nanoTime()));
    }

    /** The list hangs at its upper edge and unfolds downwards. */
    public static void list(GuiGraphicsExtractor g, Runnable draw) {
        float open = Core.guard(Features.SMOOTH, () -> Features.SMOOTH.list(System.nanoTime()), 1f);
        if (open >= 1) {
            draw.run();
            return;
        }
        g.pose().pushMatrix();
        try {
            g.pose().translate(0, LIST_TOP);
            g.pose().scale(1, 0.3f + 0.7f * open);
            g.pose().translate(0, -LIST_TOP);
            draw.run();
        } finally {
            g.pose().popMatrix();
        }
    }

    /** Where the frame around the chosen place of the hotbar is. */
    public static int place(int x) {
        return Hooks.active() ? Core.guard(Features.SMOOTH, () -> Features.SMOOTH.place(x, System.nanoTime()), x) : x;
    }
}
