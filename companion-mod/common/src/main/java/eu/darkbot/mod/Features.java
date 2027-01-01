package eu.darkbot.mod;

import eu.darkbot.mod.hud.Box;
import eu.darkbot.mod.hud.Elements;
import eu.darkbot.mod.hud.Movable;
import eu.darkbot.mod.hud.Part;
import java.util.ArrayList;
import java.util.List;

/** Everything the mod can do. The part for a Minecraft version asks these whether and how. */
public final class Features {
    private Features() {}

    // ---- what Minecraft shows itself

    public static final Part BOSS_BAR = new Part("bossbar", 0.5f, 0, (w, h) -> new Box(w / 2f - 91, 3, 182, 14));

    public static final class Scoreboard extends Part {
        public final Setting.Toggle numbers = toggle("numbers", true);

        Scoreboard() {
            super("scoreboard", 1, 0.5f, (w, h) -> new Box(w - 100, h / 2f - 50, 99, 90));
        }
    }

    public static final Scoreboard SCOREBOARD = new Scoreboard();
    public static final Part TITLE = new Part("title", 0.5f, 0.5f, (w, h) -> new Box(w / 2f - 100, h / 2f - 45, 200, 65));
    public static final Part ACTION_BAR = new Part("actionbar", 0.5f, 1, (w, h) -> new Box(w / 2f - 80, h - 74, 160, 13));
    public static final Part TAB_LIST = new Part("tablist", 0.5f, 0, (w, h) -> new Box(w / 2f - 110, 9, 220, 80));
    public static final Part HOTBAR = new Part("hotbar", 0.5f, 1, (w, h) -> new Box(w / 2f - 91, h - 49, 182, 49));
    public static final Part EFFECT_ICONS = new Part("effecticons", 1, 0, (w, h) -> new Box(w - 76, 1, 75, 50));

    public static final class Chat extends Part {
        public final Setting.Toggle clear = toggle("clear", false);
        public final Setting.Toggle time = toggle("time", false);
        public final Setting.Number history = number("history", 100, 100, 2000, 100, "");

        Chat() {
            super("chat", 0, 1, (w, h) -> new Box(0, h - 130, Math.min(w, 330), 90));
        }
    }

    public static final Chat CHAT = new Chat();

    public static final class Crosshair extends Feature {
        public final Setting.Choice shape = choice("shape", "cross", "dot", "circle", "square", "arrow");
        public final Setting.Number length = number("length", 5, 1, 12, 1, "");
        public final Setting.Number thick = number("thick", 1, 1, 4, 1, "");
        public final Setting.Number gap = number("gap", 1, 0, 8, 1, "");
        public final Setting.Colour colour = colour("colour", 0xFFFF2D46);
        public final Setting.Toggle edge = toggle("edge", true);

        Crosshair() {
            super(Group.PARTS, "crosshair", false);
        }
    }

    public static final Crosshair CROSSHAIR = new Crosshair();

    public static final class MenuSize extends Feature {
        /** 0: as set in the game. */
        public final Setting.Number inventory = number("inventory", 0, 0, 8, 1, "");
        public final Setting.Number menus = number("menus", 0, 0, 8, 1, "");

        MenuSize() {
            super(Group.PARTS, "menusize", false);
        }
    }

    public static final MenuSize MENU_SIZE = new MenuSize();

    public static final Feature CLEAR_WINDOWS = new Feature(Group.PARTS, "clearwindows", false);

    /** Windows, hotbar, chat and the player list move softly instead of jumping. Only to look at: clicks count at once. */
    public static final class Smooth extends Feature {
        public final Setting.Toggle windows = toggle("windows", true);
        public final Setting.Toggle hotbar = toggle("hotbar", true);
        public final Setting.Toggle chat = toggle("chat", true);
        public final Setting.Toggle list = toggle("list", true);
        public final Setting.Number speed = number("speed", 1, 0.5, 2, 0.25, "×");
        /** Slower still, for the pictures of the tests. */
        public double pace = 1;
        /** Counts the pictures. */
        private long frame;
        private final Motion.Opening window = new Motion.Opening();
        private final Motion.Opening players = new Motion.Opening();
        private final Motion.Glide place = new Motion.Glide();
        private final Motion.Push lines = new Motion.Push();

        Smooth() {
            super(Group.PARTS, "smooth", true);
        }

        private double speed() {
            return speed.get() * pace;
        }

        /** A picture is done. */
        public void drawn() {
            frame++;
        }

        /** How far the window is open, 0 to 1. To be asked for every window, so that going back to one does not open it again. */
        public float window(long now) {
            float open = window.at(frame, now, 0.18 / speed());
            return on() && windows.get() ? open : 1;
        }

        /** How far the player list is unfolded, 0 to 1. */
        public float list(long now) {
            float open = players.at(frame, now, 0.16 / speed());
            return on() && list.get() ? open : 1;
        }

        /** Where the frame around the chosen place of the hotbar is, on its way to `x`. */
        public int place(int x, long now) {
            double at = place.to(x, now, 24 * speed());
            return on() && hotbar.get() ? (int) Math.round(at) : x;
        }

        /** New lines in the chat, so high together. Many at once do not push it further than three. */
        public void said(double height, long now) {
            lines.add(height, 27, now, 14 * speed());
        }

        /** How much lower than usual the chat is right now. */
        public float chat(long now) {
            return on() && chat.get() ? (float) lines.left(now, 14 * speed()) : 0;
        }
    }

    public static final Smooth SMOOTH = new Smooth();

    // ---- the view

    public static final Feature FULLBRIGHT = new Feature(Group.VIEW, "fullbright", false);

    /** Makes things look near while its key is held; the wheel makes them nearer. */
    public static final class Zoom extends Feature {
        public final Setting.Key key = key("key", 'C');
        public final Setting.Number factor = number("factor", 4, 1.5, 20, 0.5, "×");
        public final Setting.Toggle smooth = toggle("smooth", true);
        private boolean held;
        private double wheel = 1;
        private double now = 1;

        Zoom() {
            super(Group.VIEW, "zoom", true);
        }

        @Override
        protected boolean key(int code, boolean down) {
            if (!key.is(code)) return false;
            held = down;
            if (down) wheel = 1;
            return true;
        }

        public boolean held() {
            return held && on();
        }

        /** The wheel while the key is held: true, the hotbar does not get it. */
        public boolean scrolled(double by) {
            if (!held()) return false;
            wheel = Math.max(1.0 / factor.get() * 1.5, Math.min(12, wheel * (by > 0 ? 1.2 : 1 / 1.2)));
            return true;
        }

        /** Once per frame, `seconds` since the last one. Answer: by how much the field of view is divided. */
        public double step(double seconds) {
            double to = held() ? Math.max(1, factor.get() * wheel) : 1;
            now = smooth.get() ? to + (now - to) * Math.exp(-seconds * 14) : to;
            if (Math.abs(now - to) < 0.002) now = to;
            return now;
        }

        public double now() {
            return now;
        }

        void release() {
            held = false;
        }
    }

    public static final Zoom ZOOM = new Zoom();

    /** Looks around while the figure goes on in its own direction. */
    public static final class Freelook extends Feature {
        public final Setting.Key key = key("key", Keys.LEFT_ALT);
        public final Setting.Toggle stay = toggle("stay", false);
        private boolean active;
        private int before;
        private float yaw;
        private float pitch;

        Freelook() {
            super(Group.VIEW, "freelook", true);
        }

        @Override
        protected boolean key(int code, boolean down) {
            if (!key.is(code)) return false;
            if (stay.get()) {
                if (down) turnOn(!active);
            } else {
                turnOn(down);
            }
            return true;
        }

        private void turnOn(boolean yes) {
            Game g = Core.game();
            if (yes == active || (yes && !g.inWorld())) return;
            active = yes;
            if (yes) {
                before = g.camera();
                yaw = g.yaw();
                pitch = g.pitch();
                if (before == 0) g.camera(1);
            } else {
                g.camera(before);
            }
        }

        public boolean active() {
            return active && on();
        }

        /** The mouse moves the camera instead of the figure, in degrees. */
        public void turn(double right, double down) {
            yaw += (float) right;
            pitch = (float) Math.max(-90, Math.min(90, pitch + down));
        }

        public float yaw() {
            return yaw;
        }

        public float pitch() {
            return pitch;
        }

        void release() {
            if (active) turnOn(false);
        }
    }

    public static final Freelook FREELOOK = (Freelook) new Freelook().markCareful();

    public static final class Fov extends Feature {
        public final Setting.Toggle still = toggle("still", true);
        /** 0: as set in the game. */
        public final Setting.Number degrees = number("degrees", 0, 0, 150, 5, "°");

        Fov() {
            super(Group.VIEW, "fov", false);
        }
    }

    public static final Fov FOV = new Fov();
    public static final Feature NO_FOG = new Feature(Group.VIEW, "nofog", false);

    /** Only a colour. */
    public static final class Tint extends Feature {
        public final Setting.Colour colour;

        Tint(String id, int standard) {
            super(Group.VIEW, id, false);
            colour = colour("colour", standard);
        }
    }

    public static final Tint SKY = new Tint("sky", 0xFF8E0E1F);
    public static final Tint HIT_COLOUR = new Tint("hitcolour", 0xB0FF2D46);
    public static final Tint GLINT = new Tint("glint", 0xFFFF2D46);

    public static final class Outline extends Feature {
        public final Setting.Colour colour = colour("colour", 0xFFFF2D46);
        public final Setting.Number thick = number("thick", 2, 1, 8, 1, "");

        Outline() {
            super(Group.VIEW, "outline", false);
        }
    }

    public static final Outline OUTLINE = new Outline();
    public static final Feature HITBOXES = new Feature(Group.VIEW, "hitboxes", false).markCareful();
    public static final Feature ITEM_PHYSICS = new Feature(Group.VIEW, "itemphysics", false);
    public static final Feature SHINY_POTIONS = new Feature(Group.VIEW, "shinypotions", false);

    public static final class HandItem extends Feature {
        public final Setting.Number size = number("size", 100, 30, 200, 5, " %");
        public final Setting.Number right = number("right", 0, -100, 100, 5, "");
        public final Setting.Number up = number("up", 0, -100, 100, 5, "");
        public final Setting.Number away = number("away", 0, -100, 100, 5, "");

        HandItem() {
            super(Group.VIEW, "handitem", false);
        }
    }

    public static final HandItem HAND_ITEM = new HandItem();

    /** How far something is moved down, in hundredths of a block. */
    public static final class Lower extends Feature {
        public final Setting.Number down;

        Lower(String id, double standard) {
            super(Group.VIEW, id, false);
            down = number("down", standard, 5, 60, 5, "");
        }
    }

    public static final Lower LOW_FIRE = new Lower("lowfire", 25);
    public static final Lower LOW_SHIELD = new Lower("lowshield", 25);

    public static final class HideArmor extends Feature {
        public final Setting.Choice whose = choice("whose", "mine", "all");

        HideArmor() {
            super(Group.VIEW, "hidearmor", false);
        }
    }

    public static final HideArmor HIDE_ARMOR = new HideArmor();
    public static final Feature OLD_ANIMATIONS = new Feature(Group.VIEW, "oldanimations", false);
    public static final Feature NO_HURT_CAM = new Feature(Group.VIEW, "nohurtcam", false);

    public static final class Particles extends Feature {
        public final Setting.Number share = number("share", 50, 0, 100, 10, " %");

        Particles() {
            super(Group.VIEW, "particles", false);
        }
    }

    public static final Particles PARTICLES = new Particles();

    public static final class Weather extends Feature {
        public final Setting.Choice kind = choice("kind", "clear", "rain", "thunder");

        Weather() {
            super(Group.VIEW, "weather", false);
        }
    }

    public static final Weather WEATHER = new Weather();

    public static final class Time extends Feature {
        public final Setting.Number hour = number("hour", 12, 0, 23.5, 0.5, "");

        Time() {
            super(Group.VIEW, "time", false);
        }

        /** 0 to 23999, 0 is six in the morning. */
        public long ticks() {
            return Math.floorMod(Math.round((hour.get() - 6) * 1000), 24_000L);
        }
    }

    public static final Time TIME = new Time();

    public static final class NameTags extends Feature {
        public final Setting.Toggle own = toggle("own", true);
        public final Setting.Toggle clear = toggle("clear", false);

        NameTags() {
            super(Group.VIEW, "nametags", false);
        }
    }

    public static final NameTags NAME_TAGS = new NameTags();

    /** Our sign beside the own name. Nobody else sees it: nothing of it goes to the server. */
    public static final class NameBadge extends Feature {
        public final Setting.Toggle tag = toggle("tag", true);
        public final Setting.Toggle list = toggle("list", true);

        NameBadge() {
            super(Group.VIEW, "badge", true);
        }
    }

    public static final NameBadge BADGE = new NameBadge();
    public static final Tint ARROW_TRAIL = new Tint("arrowtrail", 0xFFFF2D46);
    public static final Feature TNT_TIME = new Feature(Group.VIEW, "tnttime", false);
    public static final Feature HEALTH = new Feature(Group.VIEW, "health", false).markCareful();
    public static final Feature ITEM_NAMES = new Feature(Group.VIEW, "itemnames", false);
    public static final Feature BORDERLESS = new Feature(Group.VIEW, "borderless", false);

    // ---- comfort

    /** Runs all the time; sneaking stays on after one press if wanted. */
    public static final class Sprint extends Feature {
        public final Setting.Toggle run = toggle("run", true);
        public final Setting.Toggle sneak = toggle("sneak", false);
        private boolean sneaking;
        /** What of it the game has from us and must be given back. */
        private boolean runs;
        private boolean sneaks;

        Sprint() {
            super(Group.COMFORT, "sprint", false);
        }

        @Override
        protected boolean key(int code, boolean down) {
            if (!sneak.get() || !Core.game().isKey(Game.Move.SNEAK, code)) return false;
            if (down) sneaking = !sneaking;
            if (!sneaking) Core.game().hold(Game.Move.SNEAK, false);
            return true;
        }

        @Override
        protected void tick(Game g) {
            hold(g, run.get(), sneaking && sneak.get());
        }

        private void hold(Game g, boolean run, boolean sneak) {
            if (g.windowOpen()) return;
            if (run || runs) g.hold(Game.Move.SPRINT, run);
            if (sneak || sneaks) g.hold(Game.Move.SNEAK, sneak);
            runs = run;
            sneaks = sneak;
        }

        /** While it is off: with „toggle“ in the options of the game it would go on for ever. */
        void rest(Game g) {
            sneaking = false;
            if (runs || sneaks) hold(g, false, false);
        }

        void release() {
            sneaking = false;
        }
    }

    public static final Sprint SPRINT = new Sprint();
    public static final Feature DROP_STACK = new Feature(Group.COMFORT, "dropstack", false);
    public static final Feature INVENTORY_SEARCH = new Feature(Group.COMFORT, "invsearch", true);

    public static final class SlotLock extends Feature {
        public final Setting.Key key = key("key", 'L');
        /** The locked places, „0,8,39“. */
        private final Setting.Text slots = text("slots", "", 400);

        SlotLock() {
            super(Group.COMFORT, "slotlock", false);
            slots.hide();
        }

        private java.util.Set<String> places() {
            java.util.Set<String> all = new java.util.TreeSet<>(List.of(slots.get().split(",")));
            all.remove("");
            return all;
        }

        /** Places count as in the game's own inventory: 0 to 8 is the hotbar. */
        public boolean holds(int place) {
            return place >= 0 && on() && places().contains(String.valueOf(place));
        }

        public void toggle(int place) {
            java.util.Set<String> all = places();
            if (!all.remove(String.valueOf(place))) all.add(String.valueOf(place));
            slots.set(String.join(",", all));
        }
    }

    public static final SlotLock SLOT_LOCK = new SlotLock();

    /** Six short texts or commands, each on a key. */
    public static final class AutoText extends Feature {
        static final int COUNT = 6;
        public final List<Setting.Key> keys = new ArrayList<>();
        public final List<Setting.Text> texts = new ArrayList<>();

        AutoText() {
            super(Group.COMFORT, "autotext", false);
            for (int i = 1; i <= COUNT; i++) {
                keys.add(key("key" + i, Keys.NONE));
                texts.add(text("text" + i, "", 200));
            }
        }

        @Override
        protected boolean key(int code, boolean down) {
            for (int i = 0; i < COUNT; i++) {
                if (!keys.get(i).is(code) || texts.get(i).get().isBlank()) continue;
                if (down && Core.game().inWorld()) Core.game().say(texts.get(i).get().strip());
                return true;
            }
            return false;
        }
    }

    public static final AutoText AUTO_TEXT = (AutoText) new AutoText().markCareful();

    /** Hides what others should not see in a stream. */
    public static final class Streamer extends Feature {
        public final Setting.Text name = text("name", "Streamer", 16);
        public final Setting.Toggle others = toggle("others", false);
        public final Setting.Toggle place = toggle("place", true);
        public final Setting.Toggle address = toggle("address", true);

        Streamer() {
            super(Group.COMFORT, "streamer", false);
        }

        public boolean hidesPlace() {
            return on() && place.get();
        }

        /** What must not be read anywhere, and what stands there instead. */
        public Hidden hides(Game g) {
            List<Hidden.Word> found = new ArrayList<>();
            if (!on()) return new Hidden(found);
            if (address.get() && g.server() != null) {
                Hidden.Word host = Hidden.address(g.server());
                if (host != null) found.add(host);
            }
            if (!g.accountName().isEmpty()) found.add(Hidden.name(g.accountName(), name.get()));
            int n = 0;
            // The longest first: „Max“ must not break „Maximilian“.
            if (others.get()) {
                for (String one : g.players().stream().sorted((a, b) -> b.length() - a.length()).toList()) {
                    if (one.length() > 2) found.add(Hidden.name(one, Texts.of("streamer.other", ++n)));
                }
            }
            return new Hidden(found);
        }
    }

    public static final Streamer STREAMER = new Streamer();

    public static final class NoPopups extends Feature {
        public final Setting.Toggle advancements = toggle("advancements", true);
        public final Setting.Toggle recipes = toggle("recipes", true);
        public final Setting.Toggle hints = toggle("hints", true);

        NoPopups() {
            super(Group.COMFORT, "nopopups", false);
        }
    }

    public static final NoPopups NO_POPUPS = new NoPopups();

    public static final class Reconnect extends Feature {
        public final Setting.Number seconds = number("seconds", 8, 3, 60, 1, " s");

        Reconnect() {
            super(Group.COMFORT, "reconnect", true);
        }
    }

    public static final Reconnect RECONNECT = new Reconnect();
    public static final Feature TIPS = new Feature(Group.COMFORT, "tips", true);
    public static final Feature SHULKER = new Feature(Group.COMFORT, "shulker", true);
    public static final Feature CONFIRM_LEAVE = new Feature(Group.COMFORT, "confirm", false);
    public static final Feature PLAYER_MENU = new Feature(Group.COMFORT, "playermenu", true);
    public static final Feature DARKCRAFT = new Feature(Group.COMFORT, "darkcraft", true);

    public static final class Marks extends Feature {
        public final Setting.Key key = key("key", 'B');
        public final Setting.Toggle death = toggle("death", true);
        public final Setting.Toggle seen = toggle("seen", true);

        Marks() {
            super(Group.COMFORT, "waypoints", true);
        }

        @Override
        protected boolean key(int code, boolean down) {
            if (!key.is(code) || !Core.game().inWorld()) return false;
            if (down) Core.markHere();
            return true;
        }
    }

    public static final Marks WAYPOINTS = new Marks();

    /** Takes a picture without all the displays. */
    public static final class CleanShot extends Feature {
        public final Setting.Key key = key("key", Keys.NONE);

        CleanShot() {
            super(Group.COMFORT, "cleanshot", false);
        }

        @Override
        protected boolean key(int code, boolean down) {
            if (!key.is(code)) return false;
            if (down) Core.game().cleanShot();
            return true;
        }
    }

    public static final CleanShot CLEAN_SHOT = new CleanShot();

    private static final List<Feature> ALL = new ArrayList<>(Elements.all());

    static {
        ALL.addAll(List.of(
            CROSSHAIR, BOSS_BAR, SCOREBOARD, TITLE, ACTION_BAR, TAB_LIST, CHAT, HOTBAR, EFFECT_ICONS, MENU_SIZE, CLEAR_WINDOWS, SMOOTH,
            FULLBRIGHT, ZOOM, FREELOOK, FOV, NO_FOG, SKY, TIME, WEATHER, OUTLINE, HITBOXES, HIT_COLOUR, ITEM_PHYSICS, GLINT, SHINY_POTIONS,
            HAND_ITEM, LOW_FIRE, LOW_SHIELD, HIDE_ARMOR, OLD_ANIMATIONS, NO_HURT_CAM, PARTICLES, NAME_TAGS, BADGE, ARROW_TRAIL, TNT_TIME,
            HEALTH, ITEM_NAMES, BORDERLESS, SPRINT, DROP_STACK, INVENTORY_SEARCH, SLOT_LOCK, AUTO_TEXT, WAYPOINTS, STREAMER, NO_POPUPS,
            RECONNECT, SHULKER, CONFIRM_LEAVE, PLAYER_MENU, CLEAN_SHOT, TIPS, DARKCRAFT));
    }

    public static List<Feature> all() {
        return ALL;
    }

    /** Everything the editor can move: our displays and the parts of the game. */
    public static List<Movable> movable() {
        List<Movable> found = new ArrayList<>();
        for (Feature f : ALL) if (f instanceof Movable m && f.on()) found.add(m);
        return found;
    }

    /** The version part says what it has built; the rest is not shown. The displays are always there. */
    static void ready(java.util.Set<String> built) {
        for (Feature f : ALL) f.ready(f.group == Group.HUD || built.contains(f.id));
    }

    /** A window opened: what is held ends. Who sneaks at an edge goes on sneaking. */
    static void windowOpened() {
        ZOOM.release();
        FREELOOK.release();
    }

    /** All fingers off the keys: the world is another one, or the settings are. */
    static void release() {
        windowOpened();
        SPRINT.release();
    }
}
