package eu.darkbot.mod.mc;

import eu.darkbot.mod.Features;
import eu.darkbot.mod.Reconnect;
import eu.darkbot.mod.Texts;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.ConfirmScreen;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.DisconnectionDetails;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.contents.TranslatableContents;

/** The way back to a server after the connection broke, and the question before leaving one. */
public final class Connection {
    private static final Reconnect AGAIN = new Reconnect();
    private static ServerData last;
    private static String realm;
    private static DisconnectionDetails seen;
    private static int ticks;
    private static boolean sure;

    private Connection() {}

    public static void to(ServerData server) {
        last = server;
    }

    /** On the way to a Realm: its address is for this once, there is no way back with it. */
    public static void toRealm(long id) {
        last = null;
        realm = String.valueOf(id);
    }

    static String realm() {
        ServerData now = Minecraft.getInstance().getCurrentServer();
        return now == null || !now.isRealm() ? null : realm == null ? now.name : realm;
    }

    /** Every tick in a world. */
    static void playing() {
        if (++ticks == 400) AGAIN.playing();
        Minecraft mc = Minecraft.getInstance();
        ServerData now = mc.getCurrentServer();
        last = mc.hasSingleplayerServer() || now == null || now.isRealm() ? null : now;
    }

    public static Button again(DisconnectionDetails why, int width, int height) {
        if (!Hooks.active() || last == null || !Features.RECONNECT.on()) return null;
        if (why != seen) {
            seen = why;
            ticks = 0;
            AGAIN.lost(why.reason().getContents() instanceof TranslatableContents t ? t.getKey() : null, System.currentTimeMillis());
        }
        return Button.builder(label(), b -> go()).bounds(width / 2 - 100, height - 28, 200, 20).build();
    }

    private static Component label() {
        int left = AGAIN.left(System.currentTimeMillis());
        return Component.literal(left < 0 ? Texts.of("reconnect.now") : Texts.of("reconnect.left", left));
    }

    public static void count(Button button) {
        button.setMessage(label());
        if (AGAIN.due(System.currentTimeMillis())) go();
    }

    /** The window closed: nobody is carried off from somewhere else. */
    public static void stop() {
        AGAIN.stop();
    }

    private static void go() {
        ServerData server = last;
        ConnectScreen.startConnecting(new JoinMultiplayerScreen(new TitleScreen()), Minecraft.getInstance(), ServerAddress.parseString(server.ip), server, false, null);
    }

    /** True: first comes the question, and leaving goes on from there. */
    public static boolean asks(Component reason) {
        Minecraft mc = Minecraft.getInstance();
        if (sure || !Hooks.active() || !Features.CONFIRM_LEAVE.on() || mc.hasSingleplayerServer() || !(mc.gui.screen() instanceof PauseScreen)) return false;
        mc.gui.setScreen(new ConfirmScreen(
            yes -> {
                if (!yes) {
                    mc.gui.setScreen(new PauseScreen(true));
                    return;
                }
                sure = true;
                try {
                    mc.disconnectFromWorld(reason);
                } finally {
                    sure = false;
                }
            },
            Component.literal(Texts.of("confirm.title")),
            Component.empty(),
            Component.literal(Texts.of("confirm.yes")),
            Component.literal(Texts.of("confirm.no"))));
        return true;
    }
}
