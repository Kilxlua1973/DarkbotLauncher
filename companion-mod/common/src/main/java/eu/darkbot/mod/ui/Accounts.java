package eu.darkbot.mod.ui;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.link.Launcher;
import java.util.List;
import java.util.concurrent.CompletionException;
import java.util.function.Consumer;

/** The accounts of the launcher: a click, and the game goes on as somebody else. */
public final class Accounts implements View {
    /** Runs something on the game's own thread. */
    private final Consumer<Runnable> onGame;
    private String busy;
    private String said;
    private boolean bad;

    public Accounts(Consumer<Runnable> onGame) {
        this.onGame = onGame;
        if (Core.launcher().there()) Core.launcher().refresh().exceptionally(e -> null);
    }

    static boolean same(String a, String b) {
        return a.replace("-", "").equalsIgnoreCase(b.replace("-", ""));
    }

    @Override
    public void draw(Ui ui) {
        Theme t = ui.theme();
        List<Launcher.Account> all = Core.launcher().accounts();
        float w = Math.min(ui.width() - 12, 260);
        float h = Math.min(ui.height() - 12, 220);
        float x = Math.round((ui.width() - w) / 2);
        float y = Math.round((ui.height() - h) / 2);
        ui.panel(x, y, w, h, t.back(), t.accent());
        ui.fill(x + 1, y + 1, w - 2, 22, t.panel());
        ui.fill(x + 1, y + 23, w - 2, 1, t.line());
        ui.icon("person", x + 8, y + 7, 10, t.accent());
        ui.text(Texts.of("accounts.title"), x + 22, y + 8, t.text());
        ui.tool("close", Texts.of("menu.close"), x + w - 19, y + 5, 14, false, () -> ui.game().show(null));
        if (!Core.launcher().there()) {
            float at = y + 34;
            for (String line : ui.wrap(Texts.of("accounts.alone"), w - 16, false)) {
                ui.text(line, x + 8, at, t.soft());
                at += 11;
            }
            return;
        }
        List<String> words = said == null ? List.of() : ui.wrap(said, w - 16, true);
        int lines = Math.min(2, words.size());
        float room = h - 56 - 10 * Math.max(1, lines);
        float off = ui.scroll("accounts", x + 8, y + 30, w - 16, room, all.size() * 27);
        for (int i = 0; i < all.size(); i++) {
            Launcher.Account a = all.get(i);
            boolean now = same(a.uuid(), ui.game().accountId());
            float py = y + 30 + i * 27 - off;
            boolean over = ui.over(x + 8, py, w - 22, 24);
            ui.panel(x + 8, py, w - 22, 24, now ? t.cardOn() : t.card(), now || over ? t.accent() : t.line());
            ui.canvas().face(a.uuid(), x + 12, py + 4, 16);
            ui.text(ui.fit(a.name(), w - 110, false), x + 34, py + 8, t.text());
            String state = a.id().equals(busy) ? Texts.of("accounts.busy") : now ? Texts.of("accounts.now") : "";
            ui.small(state, x + w - 20 - ui.smallWidth(state), py + 9, t.accent());
            ui.area(x + 8, py, w - 22, 24, b -> {
                if (busy == null && !now) choose(ui, a);
            });
        }
        ui.scrollEnd();
        for (int i = 0; i < lines; i++) {
            String line = i == 1 && words.size() > 2 ? String.join(" ", words.subList(1, words.size())) : words.get(i);
            ui.small(ui.fit(line, w - 16, true), x + 8, y + h - 23 - 10 * (lines - i), bad ? t.warn() : t.good());
        }
        ui.button(Texts.of("accounts.add"), "plus", x + 8, y + h - 19, w - 16, 14, false, () -> Core.launcher().showLogin().exceptionally(e -> null));
    }

    private void choose(Ui ui, Launcher.Account a) {
        ui.game().clickSound();
        busy = a.id();
        said = null;
        Core.launcher().session(a.id()).thenCompose(session -> ui.game().use(session)).whenComplete((done, e) -> onGame.accept(() -> {
            busy = null;
            bad = e != null;
            said = bad ? words(e) : Texts.of("accounts.done", ui.game().accountName());
        }));
    }

    static String words(Throwable e) {
        Throwable cause = e instanceof CompletionException && e.getCause() != null ? e.getCause() : e;
        if (cause instanceof Launcher.Refused refused) {
            String known = "accounts.error." + refused.code;
            if (Texts.has(known)) return Texts.of(known);
            if (refused.getMessage() != null && !refused.getMessage().isBlank()) return refused.getMessage();
        }
        return Texts.of("accounts.error");
    }
}
