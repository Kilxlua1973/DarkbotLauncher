package eu.darkbot.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.mojang.blaze3d.platform.Monitor;
import com.mojang.blaze3d.platform.VideoMode;
import com.mojang.blaze3d.platform.Window;
import eu.darkbot.mod.mc.Borderless;
import org.lwjgl.glfw.GLFW;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(Window.class)
abstract class WindowMixin implements Borderless.Again {
    private static final String PLACE = "Lorg/lwjgl/glfw/GLFW;glfwSetWindowMonitor(JJIIIII)V";

    @Shadow
    private int windowedX;

    @Shadow
    private int windowedY;

    @Shadow
    private int windowedWidth;

    @Shadow
    private int windowedHeight;

    @Shadow
    private int x;

    @Shadow
    private int y;

    @Shadow
    private int width;

    @Shadow
    private int height;

    @Shadow
    private boolean fullscreen;

    @Shadow
    private boolean dirty;

    private boolean darkbot$borderless;
    private int[] darkbot$before;

    @Shadow
    public abstract Monitor findBestMonitor();

    @Shadow
    public abstract void changeFullscreenVideoMode();

    /** Without a monitor of its own the game takes our full screen for a window and would remember its size. */
    @Inject(method = "setMode", at = @At("HEAD"))
    private void darkbot$remember(CallbackInfo ci) {
        darkbot$before = darkbot$borderless && fullscreen ? new int[] {windowedX, windowedY, windowedWidth, windowedHeight} : null;
    }

    @Inject(method = "setMode", at = @At("TAIL"))
    private void darkbot$restore(CallbackInfo ci) {
        if (darkbot$before == null) return;
        windowedX = darkbot$before[0];
        windowedY = darkbot$before[1];
        windowedWidth = darkbot$before[2];
        windowedHeight = darkbot$before[3];
    }

    @WrapOperation(method = "setMode", at = @At(value = "INVOKE", target = PLACE, ordinal = 0, remap = false))
    private void darkbot$full(long window, long monitor, int left, int top, int w, int h, int rate, Operation<Void> place) {
        Monitor here = Borderless.wanted() ? findBestMonitor() : null;
        if (here == null) {
            darkbot$framed(window);
            place.call(window, monitor, left, top, w, h, rate);
            return;
        }
        VideoMode mode = here.getCurrentMode();
        darkbot$borderless = true;
        GLFW.glfwSetWindowAttrib(window, GLFW.GLFW_DECORATED, GLFW.GLFW_FALSE);
        x = here.getX();
        y = here.getY();
        width = mode.getWidth();
        height = mode.getHeight();
        place.call(window, 0L, x, y, width, height, GLFW.GLFW_DONT_CARE);
    }

    @WrapOperation(method = "setMode", at = @At(value = "INVOKE", target = PLACE, ordinal = 1, remap = false))
    private void darkbot$window(long window, long monitor, int left, int top, int w, int h, int rate, Operation<Void> place) {
        darkbot$framed(window);
        place.call(window, monitor, left, top, w, h, rate);
    }

    private void darkbot$framed(long window) {
        if (darkbot$borderless) GLFW.glfwSetWindowAttrib(window, GLFW.GLFW_DECORATED, GLFW.GLFW_TRUE);
        darkbot$borderless = false;
    }

    @Override
    public void darkbot$again() {
        if (!fullscreen) return;
        dirty = true;
        changeFullscreenVideoMode();
    }
}
