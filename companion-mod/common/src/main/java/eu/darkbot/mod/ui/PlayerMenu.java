package eu.darkbot.mod.ui;

import eu.darkbot.mod.Texts;

/** What can be done with somebody whose name stands in the chat. */
public final class PlayerMenu implements View {
    private final String name;
    /** Null: the server does not tell who it is. */
    private final String uuid;

    public PlayerMenu(String name, String uuid) {
        this.name = name;
        this.uuid = uuid;
    }

    @Override
    public void draw(Ui ui) {
        Theme t = ui.theme();
        float w = Math.min(ui.width() - 12, 170);
        float h = uuid == null ? 82 : 99;
        float x = Math.round((ui.width() - w) / 2);
        float y = Math.round((ui.height() - h) / 2);
        ui.panel(x, y, w, h, t.back(), t.accent());
        ui.fill(x + 1, y + 1, w - 2, 24, t.panel());
        ui.fill(x + 1, y + 25, w - 2, 1, t.line());
        if (uuid != null) ui.canvas().face(uuid, x + 6, y + 5, 16);
        ui.text(ui.fit(name, w - 52, false), x + (uuid == null ? 8 : 28), y + 9, t.text());
        ui.tool("close", Texts.of("menu.close"), x + w - 19, y + 6, 14, false, () -> ui.game().show(null));
        float at = y + 31;
        ui.button(Texts.of("player.message"), "chat", x + 6, at, w - 12, 14, false, () -> ui.game().write("/msg " + name + " "));
        ui.button(Texts.of("player.mention"), "person", x + 6, at + 17, w - 12, 14, false, () -> ui.game().write(name + " "));
        ui.button(Texts.of("player.copy"), "copy", x + 6, at + 34, w - 12, 14, false, () -> {
            ui.game().copy(name);
            ui.game().show(null);
        });
        if (uuid == null) return;
        boolean muted = ui.game().muted(uuid);
        ui.button(Texts.of(muted ? "player.unmute" : "player.mute"), muted ? "bell" : "stop", x + 6, at + 51, w - 12, 14, false, () -> ui.game().mute(uuid, !muted));
    }
}
