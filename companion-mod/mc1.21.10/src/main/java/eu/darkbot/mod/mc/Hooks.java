package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.Keys;
import java.util.Set;
import java.util.stream.Collectors;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonInfo;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Where the mixins lead to: they themselves stay as thin as possible. */
public final class Hooks {
    static final Logger LOG = LoggerFactory.getLogger("DarkBot");

    /** What this version has built, apart from the displays. */
    private static final Set<String> BUILT = Set.of(
        "crosshair", "bossbar", "scoreboard", "title", "actionbar", "tablist", "chat", "hotbar", "effecticons", "menusize", "clearwindows", "smooth",
        "fullbright", "zoom", "freelook", "fov", "nofog", "sky", "time", "weather", "outline", "hitboxes", "hitcolour", "itemphysics", "glint",
        "shinypotions", "handitem", "lowfire", "lowshield", "hidearmor", "oldanimations", "nohurtcam", "particles", "nametags", "badge", "arrowtrail",
        "tnttime", "health", "itemnames", "sprint", "dropstack", "invsearch", "slotlock", "autotext", "waypoints", "streamer", "nopopups",
        "reconnect", "shulker", "confirm", "playermenu", "cleanshot", "tips", "darkcraft", "borderless");

    static volatile boolean ready;
    private static boolean started;
    private static boolean failed;
    private static int cleanShot;
    private static int shotTicks;
    private static boolean hidesPlace;
    /** The key that comes next was held down for a while and is not pressed anew. */
    private static boolean again;
    /** How near the world is in this picture; the game asks several times for one. */
    private static double zoom = 1;
    private static boolean zoomed;

    private Hooks() {}

    private static Set<String> built() {
        return Borderless.possible() ? BUILT : BUILT.stream().filter(id -> !id.equals("borderless")).collect(Collectors.toUnmodifiableSet());
    }

    /** Something went wrong that nobody of ours can do without: the game goes on without all of it. */
    private static void broken(String where, Throwable e) {
        if (!failed) LOG.error("[DarkBot] {}", where, e);
        failed = true;
    }

    public static void tick() {
        if (!ready || failed) return;
        try {
            if (!started) {
                started = true;
                Core.start(new McGame(), built(), System.getenv(), LOG::info);
            }
            Core.tick();
        } catch (RuntimeException e) {
            broken("tick", e);
            return;
        }
        Core.guard(Features.HIT_COLOUR, Tints::hit);
        Core.guard(Features.GLINT, Tints::glint);
        Core.guard(Features.ARROW_TRAIL, Trail::tick);
        Core.guard(Features.BORDERLESS, Borderless::tick);
        if (Core.game().inWorld()) Connection.playing();
        // Without a picture (a small window, no graphics) the displays must come back all the same.
        if (cleanShot == 0) shotTicks = 0;
        else if (++shotTicks > 20) cleanShot = 0;
        if (hidesPlace != Features.STREAMER.hidesPlace()) {
            hidesPlace = !hidesPlace;
            Minecraft.getInstance().debugEntries.rebuildCurrentList();
        }
    }

    public static boolean active() {
        return started && !failed;
    }

    public static void frame(GuiGraphics g) {
        if (!active()) return;
        if (cleanShot > 0) return;
        try {
            Core.frame(new McCanvas(g));
        } catch (RuntimeException e) {
            broken("frame", e);
        }
    }

    /** True: the game does not get this key. */
    public static boolean key(int action, KeyEvent e) {
        again = action == 2;
        return active() && !again && e.key() > 0 && Core.key(e.key(), action == 1);
    }

    static boolean repeats() {
        return again;
    }

    public static boolean button(MouseButtonInfo b, int action) {
        if (!active()) return false;
        int button = b.button();
        if (action == 1 && button < 2 && !Core.game().windowOpen()) Core.tracker().click(button == 0, System.currentTimeMillis());
        return Core.key(Keys.MOUSE + button, action == 1);
    }

    public static boolean scroll(double by) {
        return active() && !Core.game().windowOpen() && Features.ZOOM.scrolled(by);
    }

    /** The mouse moved by so many degrees. True: the figure does not turn. */
    public static boolean turn(double right, double down) {
        if (!active()) return false;
        Core.tracker().turn(right, down);
        if (!Features.FREELOOK.active()) return false;
        // The game multiplies with this too when it turns the figure.
        Features.FREELOOK.turn(right * 0.15, down * 0.15);
        return true;
    }

    /** Hides everything but the world for a moment and takes the picture then. */
    static void shootClean() {
        if (cleanShot == 0) cleanShot = 3;
    }

    /** What F3 shows with „reduced debug info“ has no coordinates in it. */
    public static boolean hidesPlace() {
        return active() && Features.STREAMER.hidesPlace();
    }

    public static boolean hidesHud() {
        return cleanShot > 0;
    }

    public static double zoom() {
        if (!zoomed) {
            zoomed = true;
            zoom = Features.ZOOM.step(Core.passed());
        }
        return zoom;
    }

    /** After each frame. */
    public static void frameDone() {
        Features.SMOOTH.drawn();
        zoomed = false;
        if (cleanShot == 0 || --cleanShot != 1) return;
        Minecraft mc = Minecraft.getInstance();
        Screenshot.grab(mc.gameDirectory, mc.getMainRenderTarget(), text -> mc.execute(() -> mc.gui.getChat().addMessage(text)));
        cleanShot = 0;
    }
}
