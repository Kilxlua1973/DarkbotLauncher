package eu.darkbot.mod.mc;

import eu.darkbot.mod.Features;
import net.minecraft.client.renderer.state.level.SkyRenderState;
import org.joml.Vector3f;
import org.joml.Vector4f;

/** Time, weather and colour of the sky as this player wants to see them. */
public final class Sky {
    private Sky() {}

    /** The same day, another hour: the moon keeps its shape. */
    public static long time(long real) {
        return Hooks.active() && Features.TIME.on() ? real - Math.floorMod(real, 24_000L) + Features.TIME.ticks() : real;
    }

    public static float rain(float real) {
        if (!Hooks.active() || !Features.WEATHER.on()) return real;
        return Features.WEATHER.kind.is("clear") ? 0 : 1;
    }

    public static float thunder(float real) {
        if (!Hooks.active() || !Features.WEATHER.on()) return real;
        return Features.WEATHER.kind.is("thunder") ? 1 : 0;
    }

    private static Vector3f colour() {
        int c = Features.SKY.colour.get();
        return new Vector3f((c >> 16 & 255) / 255f, (c >> 8 & 255) / 255f, (c & 255) / 255f);
    }

    public static void colour(SkyRenderState state) {
        if (Hooks.active() && Features.SKY.on()) state.skyColor = colour();
    }

    /** Far away the land fades into this: half of our colour, or there would be an edge at the horizon. */
    public static void fog(Vector4f to) {
        if (!Hooks.active() || !Features.SKY.on()) return;
        Vector3f own = colour();
        to.set((to.x + own.x) / 2, (to.y + own.y) / 2, (to.z + own.z) / 2, to.w);
    }
}
