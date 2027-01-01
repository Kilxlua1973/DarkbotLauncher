package eu.darkbot.mod.ui;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.link.Launcher;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;

/** One's own capes, to put on and take off while playing. They are made in the launcher, and only the player sees them. */
public final class Capes {
    private static final Picture NOTHING = new Picture("cape/none", 1, 1, new int[1]);
    private static final Map<String, Picture> FRONTS = new HashMap<>();

    /** What the launcher said last; null: nothing yet. */
    private static volatile List<Launcher.Cape> all;
    private static volatile String said;
    private static volatile boolean busy;

    private Capes() {}

    /** A cape is twice as wide as high, 64 × 32 or several times that. */
    public static boolean fits(Picture p) {
        return p != null && p.width() >= 64 && p.width() % 64 == 0 && p.width() == p.height() * 2;
    }

    /** Whether wings for an elytra are drawn in it. */
    public static boolean wings(Picture p) {
        int s = p.width() / 64;
        for (int y = 0; y < 22 * s; y++) {
            for (int x = 22 * s; x < 46 * s; x++) {
                if (p.argb()[y * p.width() + x] >>> 24 > 127) return true;
            }
        }
        return false;
    }

    /** The side others would see. */
    static Picture front(Launcher.Cape cape) {
        return FRONTS.computeIfAbsent(cape.id(), id -> {
            Picture whole = Core.game().read(cape.file());
            if (!fits(whole)) return NOTHING;
            int s = whole.width() / 64;
            int[] argb = new int[160 * s * s];
            for (int y = 0; y < 16 * s; y++) System.arraycopy(whole.argb(), (y + s) * whole.width() + s, argb, y * 10 * s, 10 * s);
            return new Picture("cape/" + id.toLowerCase(java.util.Locale.ROOT), 10 * s, 16 * s, argb);
        });
    }

    static void refresh() {
        said = null;
        if (Core.launcher().there()) heard(Core.launcher().capes().thenAccept(list -> all = list));
    }

    private static void heard(CompletableFuture<Void> answer) {
        busy = true;
        answer.whenComplete((done, e) -> {
            said = e == null ? null : Accounts.words(e);
            busy = false;
        });
    }

    static void draw(Ui ui, float x, float y, float w, float h) {
        Theme t = ui.theme();
        Launcher.Cape on = Core.launcher().cape();
        if (!Core.launcher().there()) {
            float at = y + 4;
            for (String line : ui.wrap(Texts.of("capes.alone"), w, false)) {
                ui.text(line, x, at, t.soft());
                at += 11;
            }
            if (on == null) return;
        } else {
            float at = y + 2;
            for (String line : ui.wrap(said != null ? said : Texts.of("capes.hint"), w - 128, true)) {
                ui.small(line, x, at, said != null ? t.warn() : t.soft());
                at += ui.smallLine();
            }
            ui.button(Texts.of("capes.make"), "plus", x + w - 120, y, 120, 14, true, () -> Core.launcher().showCapes().exceptionally(e -> null));
        }
        List<Launcher.Cape> known = all;
        List<Launcher.Cape> shown = !Core.launcher().there() || known == null ? on == null ? List.of() : List.of(on) : known;
        float top = y + 30;
        float room = h - 30;
        float wide = 62;
        float high = 78;
        int columns = Math.max(1, (int) ((w - 2) / (wide + 5)));
        int rows = (shown.size() + columns) / columns;
        float off = ui.scroll("capes", x, top, w, room, rows * (high + 5) - 5);
        for (int i = 0; i <= shown.size(); i++) {
            Launcher.Cape cape = i == 0 ? null : shown.get(i - 1);
            float px = x + i % columns * (wide + 5);
            float py = top + i / columns * (high + 5) - off;
            if (py + high < top || py > top + room) continue;
            boolean worn = on == null ? cape == null : cape != null && cape.id().equals(on.id());
            boolean over = ui.over(px, py, wide, high);
            ui.panel(px, py, wide, high, worn ? t.cardOn() : t.card(), worn || over ? t.accent() : t.line());
            if (cape == null) ui.icon("close", px + 21, py + 22, 20, t.soft());
            else ui.canvas().picture(front(cape), px + 14, py + 6, 34, 54.4f, 0xFFFFFFFF);
            String name = ui.fit(cape == null ? Texts.of("capes.none") : cape.name(), wide - 8, true);
            ui.small(name, px + (wide - ui.smallWidth(name)) / 2, py + high - 12, worn ? t.accent() : t.text());
            if (worn) ui.icon("check", px + wide - 13, py + 4, 9, t.accent());
            ui.area(px, py, wide, high, b -> {
                if (worn || busy || !Core.launcher().there()) return;
                ui.game().clickSound();
                heard(Core.launcher().wear(cape == null ? null : cape.id()));
            });
        }
        ui.scrollEnd();
    }

    /** For tests: as if the game had just started. */
    static void forget() {
        all = null;
        said = null;
        busy = false;
        FRONTS.clear();
        Arrays.fill(NOTHING.argb(), 0);
    }
}
