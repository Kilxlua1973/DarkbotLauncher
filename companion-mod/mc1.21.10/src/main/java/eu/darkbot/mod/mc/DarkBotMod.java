package eu.darkbot.mod.mc;

import net.fabricmc.api.ClientModInitializer;

/** Fabric calls this very early. Everything starts with the first tick, when the game is complete. */
public final class DarkBotMod implements ClientModInitializer {
    @Override
    public void onInitializeClient() {
        Hooks.ready = true;
    }
}
