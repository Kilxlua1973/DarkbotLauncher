package eu.darkbot.mod.mc;

import eu.darkbot.mod.Features;
import net.minecraft.client.Minecraft;
import net.minecraft.core.particles.DustParticleOptions;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.projectile.arrow.AbstractArrow;

/** Dots of dust behind the arrows this player shot. */
final class Trail {
    private Trail() {}

    static void tick() {
        Minecraft mc = Minecraft.getInstance();
        if (!Features.ARROW_TRAIL.on() || mc.level == null || mc.isPaused()) return;
        DustParticleOptions dust = new DustParticleOptions(Features.ARROW_TRAIL.colour.get() & 0xFFFFFF, 0.8f);
        for (Entity e : mc.level.entitiesForRendering()) {
            if (!(e instanceof AbstractArrow arrow) || arrow.getOwner() != mc.player) continue;
            double dx = e.getX() - e.xo;
            double dy = e.getY() - e.yo;
            double dz = e.getZ() - e.zo;
            // One that sticks somewhere leaves nothing behind.
            if (dx * dx + dy * dy + dz * dz < 0.05) continue;
            for (int i = 0; i < 4; i++) mc.level.addParticle(dust, e.xo + dx * i / 4, e.yo + dy * i / 4, e.zo + dz * i / 4, 0, 0, 0);
        }
    }
}
