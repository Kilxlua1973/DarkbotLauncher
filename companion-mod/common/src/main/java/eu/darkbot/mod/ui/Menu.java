package eu.darkbot.mod.ui;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Crosshairs;
import eu.darkbot.mod.Feature;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.Group;
import eu.darkbot.mod.Keys;
import eu.darkbot.mod.Setting;
import eu.darkbot.mod.Texts;
import eu.darkbot.mod.Waypoints;
import eu.darkbot.mod.games.Arcade;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** The mod menu: everything there is, as cards; the settings of one of them; sets, waypoints and small games. */
public final class Menu implements View {
    public enum Tab {
        MODS,
        SETS,
        POINTS,
        CAPES,
        GAMES
    }

    private static final int[] PRESETS = {
        0xFFF5F1F2, 0xFFFF2D46, 0xFFFB923C, 0xFFFBBF24, 0xFF4ADE80, 0xFF22D3EE, 0xFF60A5FA, 0xFFA78BFA, 0xFFF472B6, 0xFF000000};

    /** Kept until the game ends: the menu opens where it was. */
    private static Tab tab = Tab.MODS;
    private static String shown = "all";
    private String search = "";
    private Feature open;
    private Setting.Colour picking;
    /** Asked before something is thrown away: what, until the second click. */
    private Object sure;
    private String newSet = "";
    private Waypoints.Point renaming;
    private String newName = "";
    private float x;
    private float y;
    private float w;
    private float h;

    public Menu() {
        go(tab);
    }

    public Menu(Tab at) {
        go(at);
    }

    public Menu(Feature feature) {
        tab = Tab.MODS;
        open = feature;
    }

    private static String name(Tab one) {
        return Texts.of("tab." + one.name().toLowerCase(Locale.ROOT));
    }

    private void go(Tab to) {
        tab = to;
        open = null;
        sure = null;
        if (to == Tab.CAPES) Capes.refresh();
    }

    static float logoWidth(Ui ui) {
        return ui.textWidth("DarkBot") + 13;
    }

    static void logo(Ui ui, float x, float y) {
        ui.icon("robot", x, y - 1, 10, ui.theme().accent());
        ui.text("Dark", x + 13, y, ui.theme().text());
        ui.text("Bot", x + 13 + ui.textWidth("Dark"), y, ui.theme().accent());
    }

    @Override
    public void behind(Canvas c) {
        c.fill(0, 0, c.width(), c.height(), 0x80000000);
    }

    @Override
    public void draw(Ui ui) {
        Theme t = ui.theme();
        w = Math.min(ui.width() - 12, 520);
        h = Math.min(ui.height() - 12, 290);
        x = Math.round((ui.width() - w) / 2);
        y = Math.round((ui.height() - h) / 2);
        ui.panel(x, y, w, h, t.back(), t.accent());
        ui.fill(x + 1, y + 1, w - 2, 22, t.panel());
        ui.fill(x + 1, y + 23, w - 2, 1, t.line());
        logo(ui, x + 8, y + 8);
        float at = x + 8 + logoWidth(ui) + 14;
        float names = 0;
        for (Tab one : Tab.values()) names += ui.textWidth(name(one)) + 2;
        // In a small window they move together.
        float more = Math.max(2, Math.min(12, (x + w - 58 - at - names) / Tab.values().length));
        for (Tab one : Tab.values()) {
            String name = name(one);
            float wide = ui.textWidth(name) + more;
            boolean now = one == tab;
            boolean over = ui.over(at, y + 1, wide, 22);
            ui.text(name, at + more / 2, y + 8, now || over ? t.text() : t.soft());
            if (now) ui.fill(at, y + 22, wide, 2, t.accent());
            ui.area(at, y + 1, wide, 22, b -> {
                go(one);
                ui.game().clickSound();
            });
            at += wide + 2;
        }
        ui.tool("close", Texts.of("menu.close"), x + w - 19, y + 5, 14, false, () -> ui.game().show(null));
        ui.tool(Core.config().light() ? "moon" : "sun", Texts.of(Core.config().light() ? "menu.dark" : "menu.light"), x + w - 36, y + 5, 14, false,
            () -> Core.config().light(!Core.config().light()));
        ui.tool("pencil", Texts.of("menu.edit"), x + w - 53, y + 5, 14, false, () -> ui.game().show(ui.game().inWorld() ? new Editor() : null));
        switch (tab) {
            case MODS -> mods(ui, t);
            case SETS -> sets(ui, t);
            case POINTS -> points(ui, t);
            case CAPES -> Capes.draw(ui, x + 8, y + 30, w - 16, h - 36);
            case GAMES -> Arcade.draw(ui, x + 8, y + 30, w - 16, h - 36);
        }
    }

    // ---- mods

    private void mods(Ui ui, Theme t) {
        float side = 88;
        ui.fill(x + side, y + 24, 1, h - 25, t.line());
        List<String> groups = new ArrayList<>(List.of("all", "on"));
        for (Group g : Group.values()) groups.add(g.id());
        float at = y + 30;
        for (String g : groups) {
            boolean now = open == null ? g.equals(shown) : g.equals(open.group.id());
            boolean over = ui.over(x + 4, at, side - 8, 15);
            if (now) ui.fill(x + 4, at, side - 8, 15, t.cardOn());
            if (now) ui.fill(x + 4, at, 2, 15, t.accent());
            ui.text(ui.fit(Texts.of("group." + g), side - 18, false), x + 10, at + 4, now || over ? t.text() : t.soft());
            ui.area(x + 4, at, side - 8, 15, b -> {
                shown = g;
                open = null;
                search = "";
                ui.scrollTo("cards", 0);
                ui.game().clickSound();
            });
            at += 17;
        }
        float foot = y + h - 44;
        ui.small(Texts.of("menu.key"), x + 8, foot, t.soft());
        key(ui, "menukey", Core.config().menuKey(), x + 6, foot + 9, side - 12);
        boolean on = Core.config().on();
        ui.toggle(x + 6, y + h - 14, on);
        ui.small(Texts.of(on ? "menu.allOn" : "menu.allOff"), x + 28, y + h - 12, on ? t.text() : t.warn());
        ui.area(x + 4, y + h - 16, side - 8, 14, b -> Core.config().on(!on));
        if (open != null) one(ui, t, x + side + 8, y + 30, w - side - 14, h - 36);
        else cards(ui, t, x + side + 8, y + 30, w - side - 14, h - 36);
    }

    private static List<Feature> found(String group, String words) {
        List<Feature> found = new ArrayList<>();
        String[] parts = words.toLowerCase(Locale.ROOT).strip().split("\\s+");
        for (Feature f : Features.all()) {
            if (!f.ready()) continue;
            if (words.isBlank() && !group.equals("all") && !(group.equals("on") ? f.chosen() : f.group.id().equals(group))) continue;
            String all = (Texts.name(f) + " " + Texts.about(f) + " " + f.id).toLowerCase(Locale.ROOT);
            boolean has = true;
            for (String part : parts) has &= all.contains(part);
            if (has) found.add(f);
        }
        return found;
    }

    private void cards(Ui ui, Theme t, float cx, float cy, float cw, float ch) {
        ui.field("search", search, Texts.of("menu.search"), 40, cx, cy, cw, s -> search = s, null);
        List<Feature> found = found(shown, search);
        int columns = Math.max(1, (int) (cw / 125));
        float wide = (cw - 6 - (columns - 1) * 5) / columns;
        float high = 36;
        int rows = (found.size() + columns - 1) / columns;
        float top = cy + 19;
        float room = ch - 19;
        float off = ui.scroll("cards", cx, top, cw, room, rows * (high + 5) - 5);
        if (found.isEmpty()) ui.text(Texts.of("menu.nothing"), cx + 4, top + 6, t.soft());
        for (int i = 0; i < found.size(); i++) {
            float px = cx + i % columns * (wide + 5);
            float py = top + i / columns * (high + 5) - off;
            if (py + high < top || py > top + room) continue;
            card(ui, t, found.get(i), px, py, wide, high);
        }
        ui.scrollEnd();
    }

    private void card(Ui ui, Theme t, Feature f, float px, float py, float pw, float ph) {
        boolean on = f.chosen();
        boolean over = ui.over(px, py, pw, ph);
        ui.panel(px, py, pw, ph, on ? t.cardOn() : t.card(), on || over ? t.accent() : t.line());
        ui.icon(icon(f), px + 6, py + 6, 12, on ? t.accent() : t.soft());
        ui.area(px, py, pw, ph, b -> {
            ui.game().clickSound();
            if (b == 1) open(ui, f);
            else f.set(!f.chosen());
        });
        ui.text(ui.fit(Texts.name(f), pw - 48, false), px + 22, py + 8, on ? t.text() : Theme.mix(t.text(), t.soft(), 0.5f));
        List<String> lines = ui.wrap(Texts.about(f), pw - 12, true);
        String first = lines.size() > 1 ? ui.fit(lines.get(0) + " …", pw - 12, true) : lines.get(0);
        ui.small(f.faulty() ? ui.fit(Texts.of("menu.faulty"), pw - 12, true) : first, px + 6, py + 24, f.faulty() ? t.warn() : t.soft());
        ui.tool("dots", Texts.of("menu.set"), px + pw - 18, py + 5, 13, false, () -> open(ui, f));
        if (over && lines.size() > 1 && !ui.over(px + pw - 18, py + 5, 13, 13)) ui.hint(Texts.about(f));
    }

    private void open(Ui ui, Feature f) {
        open = f;
        picking = null;
        sure = null;
        ui.scrollTo("set", 0);
    }

    private static final Map<String, String> ICONS = Map.ofEntries(
        Map.entry("ping", "signal"), Map.entry("cps", "mouse"), Map.entry("tps", "pulse"), Map.entry("clock", "clock"), Map.entry("day", "sun"),
        Map.entry("playtime", "clock"), Map.entry("speed", "boot"), Map.entry("reach", "target"), Map.entry("combo", "sword"),
        Map.entry("jumpreset", "boot"), Map.entry("coords", "globe"), Map.entry("compass", "compass"), Map.entry("keys", "keys"),
        Map.entry("mousemove", "mouse"), Map.entry("armor", "armor"), Map.entry("effects", "potion"), Map.entry("itemcount", "cube"),
        Map.entry("saturation", "food"), Map.entry("shieldstate", "shield"), Map.entry("light", "sun"), Map.entry("packs", "layers"),
        Map.entry("crosshair", "crosshair"), Map.entry("bossbar", "heart"), Map.entry("scoreboard", "list"), Map.entry("title", "text"),
        Map.entry("actionbar", "text"), Map.entry("tablist", "list"), Map.entry("chat", "chat"), Map.entry("hotbar", "grid"),
        Map.entry("effecticons", "potion"), Map.entry("menusize", "monitor"), Map.entry("clearwindows", "eye"), Map.entry("smooth", "sparkle"), Map.entry("fullbright", "sun"),
        Map.entry("zoom", "search"), Map.entry("freelook", "eye"), Map.entry("fov", "eye"), Map.entry("nofog", "cloud"), Map.entry("sky", "palette"),
        Map.entry("time", "moon"), Map.entry("weather", "cloud"), Map.entry("outline", "cube"), Map.entry("hitboxes", "box"),
        Map.entry("hitcolour", "palette"), Map.entry("itemphysics", "drop"), Map.entry("glint", "sparkle"), Map.entry("shinypotions", "potion"),
        Map.entry("handitem", "hand"), Map.entry("lowfire", "flame"), Map.entry("lowshield", "shield"), Map.entry("hidearmor", "shirt"),
        Map.entry("oldanimations", "hand"), Map.entry("nohurtcam", "heart"), Map.entry("particles", "sparkle"), Map.entry("nametags", "person"), Map.entry("badge", "star"),
        Map.entry("arrowtrail", "arrow"), Map.entry("tnttime", "bomb"), Map.entry("health", "heart"), Map.entry("itemnames", "text"),
        Map.entry("borderless", "monitor"), Map.entry("sprint", "boot"), Map.entry("dropstack", "drop"), Map.entry("invsearch", "search"),
        Map.entry("slotlock", "lock"), Map.entry("autotext", "chat"), Map.entry("waypoints", "flag"), Map.entry("streamer", "camera"),
        Map.entry("nopopups", "bell"), Map.entry("reconnect", "refresh"), Map.entry("shulker", "package"), Map.entry("confirm", "door"),
        Map.entry("playermenu", "person"), Map.entry("cleanshot", "picture"), Map.entry("tips", "star"), Map.entry("darkcraft", "server"));

    public static String icon(Feature f) {
        return ICONS.getOrDefault(f.id, "monitor");
    }

    /** The settings of one feature. */
    private void one(Ui ui, Theme t, float cx, float cy, float cw, float ch) {
        Feature f = open;
        ui.tool("back", Texts.of("menu.back"), cx, cy, 14, false, () -> open = null);
        ui.icon(icon(f), cx + 20, cy + 1, 12, t.accent());
        ui.text(ui.fit(Texts.name(f), cw - 130, false), cx + 37, cy + 4, t.text());
        ui.button(Texts.of("menu.reset"), null, cx + cw - 88, cy, 62, 14, false, f::reset);
        ui.toggle(cx + cw - 20, cy + 2, f.chosen());
        ui.area(cx + cw - 22, cy, 22, 14, b -> {
            ui.game().clickSound();
            f.set(!f.chosen());
        });
        float at = cy + 20;
        for (String line : ui.wrap(Texts.about(f), cw - 4, true)) {
            ui.small(line, cx, at, t.soft());
            at += ui.smallLine();
        }
        for (String warning : new String[] {f.careful() ? "menu.careful" : null, f.faulty() ? "menu.faulty.text" : null}) {
            if (warning == null) continue;
            at += 2;
            for (String line : ui.wrap(Texts.of(warning), cw - 4, true)) {
                ui.small(line, cx, at, t.warn());
                at += ui.smallLine();
            }
        }
        at += 4;
        float top = at;
        float room = cy + ch - top;
        float content = 0;
        for (Setting<?> s : f.shown()) content += rowHeight(s);
        if (f == Features.CROSSHAIR) content += 44;
        float off = ui.scroll("set", cx, top, cw, room, content);
        at = top - off;
        if (f == Features.CROSSHAIR) {
            ui.panel(cx, at, 60, 40, 0xFF5B7A4A, t.line());
            Crosshairs.paint(ui.canvas(), Features.CROSSHAIR, cx + 30, at + 20);
            at += 44;
        }
        for (Setting<?> s : f.shown()) {
            row(ui, t, f, s, cx, at, cw - 6);
            at += rowHeight(s);
        }
        if (f.shown().isEmpty()) ui.text(Texts.of("menu.noSettings"), cx, top + 4, t.soft());
        ui.scrollEnd();
    }

    private float rowHeight(Setting<?> s) {
        return s == picking ? 84 : 19;
    }

    private void row(Ui ui, Theme t, Feature f, Setting<?> s, float cx, float cy, float cw) {
        ui.fill(cx, cy + rowHeight(s) - 2, cw, 1, Theme.alpha(t.line(), 120));
        ui.text(ui.fit(Texts.name(f, s), cw / 2 - 4, false), cx + 2, cy + 5, t.text());
        float half = cx + cw / 2;
        float wide = cw / 2 - 2;
        switch (s) {
            case Setting.Toggle one -> {
                ui.toggle(cx + cw - 20, cy + 4, one.get());
                ui.area(cx, cy, cw, 17, b -> {
                    ui.game().clickSound();
                    one.set(!one.get());
                });
            }
            case Setting.Number one -> {
                String value = one.text();
                ui.text(value, cx + cw - 2 - ui.textWidth(value), cy + 5, t.accent());
                ui.slider(half, cy + 4, wide - 44, (one.get() - one.min) / (one.max - one.min), v -> one.set(one.min + v * (one.max - one.min)));
            }
            case Setting.Choice one -> {
                ui.panel(half, cy + 1, wide, 14, t.card(), t.line());
                String name = ui.fit(Texts.option(f, one, one.get()), wide - 30, false);
                ui.text(name, half + (wide - ui.textWidth(name)) / 2, cy + 4, t.text());
                ui.tool("back", Texts.of("menu.before"), half, cy + 1, 14, false, () -> one.next(-1));
                ui.tool("forward", Texts.of("menu.next"), half + wide - 14, cy + 1, 14, false, () -> one.next(1));
            }
            case Setting.Text one ->
                ui.field(f.id + "." + one.id, one.get(), Texts.of("menu.empty"), one.max, half, cy + 1, wide, one::set, null);
            case Setting.Key one -> key(ui, f.id + "." + one.id, one, half, cy + 1, wide);
            case Setting.Colour one -> colour(ui, t, one, cx, cy, cw);
        }
    }

    private static void key(Ui ui, String id, Setting.Key s, float x, float y, float w) {
        boolean waits = ui.waitsFor(id);
        String name = waits ? Texts.of("menu.press") : Keys.name(s.get(), ui.game().letter(s.get()));
        ui.button(name, null, x, y, w, 14, waits, () -> ui.waitForKey(id, s::set));
    }

    private void colour(Ui ui, Theme t, Setting.Colour s, float cx, float cy, float cw) {
        int now = s.get();
        String hex = String.format("#%06X", now & 0xFFFFFF);
        ui.text(hex, cx + cw - 26 - ui.textWidth(hex), cy + 5, t.soft());
        ui.panel(cx + cw - 22, cy + 2, 20, 12, now | 0xFF000000, picking == s ? t.accent() : t.line());
        ui.area(cx, cy, cw, 17, b -> {
            ui.game().clickSound();
            picking = picking == s ? null : s;
        });
        if (picking != s) return;
        float each = (cw - 4) / PRESETS.length;
        for (int i = 0; i < PRESETS.length; i++) {
            int preset = PRESETS[i];
            float px = cx + 2 + i * each;
            ui.panel(px, cy + 18, each - 3, 11, preset, (now & 0xFFFFFF) == (preset & 0xFFFFFF) ? t.accent() : t.line());
            ui.area(px, cy + 18, each - 3, 11, b -> s.set(preset & 0xFFFFFF | now & 0xFF000000));
        }
        float[] hsb = Theme.hsb(now);
        String[] names = {"hue", "saturation", "brightness", "opacity"};
        for (int i = 0; i < 4; i++) {
            int which = i;
            float py = cy + 33 + i * 12;
            ui.small(Texts.of("colour." + names[i]), cx + 2, py + 2, t.soft());
            double at = i == 0 ? hsb[0] / 360 : i == 3 ? (now >>> 24) / 255.0 : hsb[i];
            ui.slider(cx + cw / 3, py, cw * 2 / 3 - 4, at, v -> {
                float[] to = Theme.hsb(s.get());
                int alpha = s.get() >>> 24;
                if (which == 3) alpha = (int) Math.round(v * 255);
                else to[which] = (float) (which == 0 ? Math.min(v * 360, 359) : v);
                // A grey has no hue: the slider would jump back to red.
                if (which == 0 && to[1] == 0) to[1] = 0.8f;
                s.set(Theme.alpha(Theme.hsb(to[0], to[1], to[2]), alpha));
            });
        }
    }

    // ---- sets

    private void sets(Ui ui, Theme t) {
        float cx = x + 8;
        float cw = w - 16;
        ui.small(ui.fit(Texts.of("sets.hint"), cw, true), cx, y + 30, t.soft());
        ui.field("newset", newSet, Texts.of("sets.name"), 24, cx, y + 42, cw - 96, s -> newSet = s, this::addSet);
        ui.button(Texts.of("sets.add"), "plus", cx + cw - 92, y + 42, 92, 14, true, this::addSet);
        List<String> all = Core.config().sets();
        float top = y + 62;
        float off = ui.scroll("sets", cx, top, cw, h - 68, all.size() * 23);
        for (int i = 0; i < all.size(); i++) {
            String name = all.get(i);
            boolean now = name.equals(Core.config().active());
            float py = top + i * 23 - off;
            ui.panel(cx, py, cw - 6, 20, now ? t.cardOn() : t.card(), now ? t.accent() : t.line());
            ui.text(name, cx + 8, py + 6, t.text());
            if (now) ui.small(Texts.of("sets.now"), cx + cw - 12 - ui.smallWidth(Texts.of("sets.now")), py + 7, t.accent());
            ui.area(cx, py, cw - 6, 20, b -> {
                ui.game().clickSound();
                Core.config().use(name);
            });
            if (now || all.size() < 2) continue;
            boolean asked = name.equals(sure);
            ui.button(Texts.of(asked ? "menu.sure" : "menu.delete"), "trash", cx + cw - 96, py + 3, 86, 14, asked, () -> {
                if (asked) Core.config().remove(name);
                sure = asked ? null : name;
            });
        }
        ui.scrollEnd();
    }

    private void addSet() {
        if (Core.config().add(newSet) != null) newSet = "";
    }

    // ---- waypoints

    private void points(Ui ui, Theme t) {
        float cx = x + 8;
        float cw = w - 16;
        if (!ui.game().inWorld()) {
            ui.text(Texts.of("waypoints.outside"), cx, y + 34, t.soft());
            return;
        }
        List<Waypoints.Point> all = Core.waypoints().ofWorld(ui.game());
        ui.small(ui.fit(Texts.of("waypoints.hint", Keys.name(Features.WAYPOINTS.key.get(), ui.game().letter(Features.WAYPOINTS.key.get()))), cw - 100, true), cx, y + 33, t.soft());
        ui.button(Texts.of("waypoints.here"), "plus", cx + cw - 96, y + 29, 96, 14, true, () -> {
            var g = ui.game();
            Core.waypoints().add(g, Texts.of("waypoints.new", all.size() + 1), (int) Math.floor(g.x()), (int) Math.floor(g.y()), (int) Math.floor(g.z()));
        });
        float top = y + 49;
        float off = ui.scroll("points", cx, top, cw, h - 55, all.size() * 23);
        if (all.isEmpty()) ui.text(Texts.of("waypoints.none"), cx + 2, top + 6, t.soft());
        for (int i = 0; i < all.size(); i++) point(ui, t, all.get(i), cx, top + i * 23 - off, cw - 6);
        ui.scrollEnd();
    }

    private void point(Ui ui, Theme t, Waypoints.Point p, float px, float py, float pw) {
        ui.panel(px, py, pw, 20, t.card(), t.line());
        ui.fill(px + 5, py + 5, 10, 10, p.colour());
        ui.area(px + 3, py + 3, 14, 14, b -> {
            float[] hsb = Theme.hsb(p.colour());
            Core.waypoints().replace(p, p.coloured(Theme.hsb(hsb[0] + 30, 0.75f, 1)));
        });
        if (p.equals(renaming)) {
            Runnable done = () -> {
                if (!newName.isBlank()) Core.waypoints().replace(p, p.named(newName));
                renaming = null;
            };
            ui.field("point", newName, "", 32, px + 20, py + 3, 130, s -> newName = s, done);
            ui.tool("check", Texts.of("menu.done"), px + 153, py + 3, 14, false, done);
        } else {
            ui.text(ui.fit(p.name(), 130, false), px + 20, py + 6, p.shown() ? t.text() : t.soft());
            ui.area(px + 20, py + 2, 130, 16, b -> {
                renaming = p;
                newName = p.name();
                ui.focus("point");
            });
        }
        String place = p.x() + " " + p.y() + " " + p.z();
        String shown = Features.STREAMER.hidesPlace() ? "•••" : place;
        String dimension = p.dimension().substring(p.dimension().indexOf(':') + 1);
        String known = Texts.of("dimension." + dimension);
        ui.small(ui.fit(shown + " · " + (known.startsWith("dimension.") ? dimension : known), pw - 256, true), px + 172, py + 7, t.soft());
        ui.tool(p.shown() ? "eye" : "close", Texts.of(p.shown() ? "waypoints.hide" : "waypoints.show"), px + pw - 52, py + 3, 14, p.shown(), () -> Core.waypoints().toggle(p));
        ui.tool("copy", Texts.of("waypoints.copy"), px + pw - 35, py + 3, 14, false, () -> ui.game().copy(place));
        boolean asked = p.equals(sure);
        ui.tool("trash", Texts.of(asked ? "menu.sure" : "menu.delete"), px + pw - 18, py + 3, 14, asked, () -> {
            if (asked) Core.waypoints().remove(p);
            sure = asked ? null : p;
        });
    }

    @Override
    public boolean key(Ui ui, int code) {
        if (tab == Tab.GAMES && Arcade.key(code)) return true;
        if (Core.config().menuKey().is(code)) {
            ui.game().show(null);
            return true;
        }
        if (code == Keys.ESCAPE && open != null) {
            open = null;
            return true;
        }
        return false;
    }

    @Override
    public void closed() {
        Core.save();
    }
}
