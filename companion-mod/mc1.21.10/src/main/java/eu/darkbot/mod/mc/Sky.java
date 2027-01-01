package eu.darkbot.mod.mc;

import eu.darkbot.mod.Features;
import net.minecraft.client.renderer.state.SkyRenderState;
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

    public static void colour(SkyRenderState state) {
        if (Hooks.active() && Features.SKY.on()) state.skyColor = 0xFF000000 | Features.SKY.colour.get();
    }

    /** Far away the land fades into this: half of our colour, or there would be an edge at the horizon. */
    public static Vector4f fog(Vector4f to) {
        if (!Hooks.active() || !Features.SKY.on()) return to;
        int c = Features.SKY.colour.get();
        return new Vector4f((to.x + (c >> 16 & 255) / 255f) / 2, (to.y + (c >> 8 & 255) / 255f) / 2, (to.z + (c & 255) / 255f) / 2, to.w);
    }
}
