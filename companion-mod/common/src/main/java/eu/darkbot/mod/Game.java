package eu.darkbot.mod;

import eu.darkbot.mod.link.Launcher;
import eu.darkbot.mod.ui.View;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * What the common part asks Minecraft. Every supported version has one implementation; all of it is called on the game's own
 * thread.
 */
public interface Game {
    /** An item in the inventory. `left` and `max`: how much wear it stands, `max` 0 if it does not wear. */
    record Gear(Object stack, String name, int count, int total, int left, int max) {
        public boolean wears() {
            return max > 0;
        }

        public int percent() {
            return max > 0 ? Math.round(100f * left / max) : 100;
        }
    }

    /** A potion effect. `ticks` below 0: endless. */
    record Effect(Object icon, String name, int level, int ticks, boolean good) {}

    /** A place in the world on the screen, in GUI units, and how far away it is. */
    record Spot(float x, float y, double distance) {}

    /** A line above something in the world that the player can see: a creeper is no wall-hack. */
    record Label(double x, double y, double z, String text, int colour) {}

    enum Move {
        FORWARD,
        LEFT,
        BACK,
        RIGHT,
        JUMP,
        SNEAK,
        SPRINT,
        ATTACK,
        USE
    }

    /** „26.4.1“ */
    String version();

    /** The folder for our files, inside this profile. */
    Path folder();

    boolean german();

    boolean inWorld();

    /** A window of the game or of ours is open. */
    boolean windowOpen();

    int fps();

    /** Milliseconds, below 0 if there is no server. */
    int ping();

    double x();

    double y();

    double z();

    float yaw();

    float pitch();

    long day();

    /** 0 to 23999, 0 is six in the morning. */
    int dayTicks();

    /** Name for people, empty if unknown. */
    String biome();

    /** „minecraft:overworld“ */
    String dimension();

    int blockLight();

    int skyLight();

    float saturation();

    /** Head to feet, only what is worn. */
    List<Gear> armor();

    /** Null: empty hand. */
    Gear mainHand();

    Gear offHand();

    List<Effect> effects();

    /** Something to look at in the editor, for a player without armour and effects. */
    List<Gear> sampleArmor();

    List<Effect> sampleEffects();

    /** The resource packs that are switched on, the top one first. */
    List<String> packs();

    /** 0: ready, up to 1: just broken; below 0: no shield. */
    float shieldWait();

    boolean pressed(Move move);

    /** Presses the key for it, as if a finger were on it. */
    void hold(Move move, boolean down);

    /** Whether this key is set for it in the game. */
    boolean isKey(Move move, int code);

    /** 0 through the eyes, 1 from behind, 2 from the front. */
    int camera();

    void camera(int mode);

    double health();

    /** Lines above things in the world, only for what the player can see. */
    List<Label> labels();

    /** The address of the server, null in one's own world. */
    String server();

    /** What tells one Realm from another, null anywhere else: its address is a new one every time. */
    default String realm() {
        return null;
    }

    /** The folder of one's own world, null on a server. */
    String world();

    /** Null: behind the camera. */
    Spot spot(double x, double y, double z);

    /** The letter on this keyboard for a key code, null if it has none. */
    String letter(int code);

    /** The names of everybody who is on this server, without one's own. */
    List<String> players();

    /** A picture from the disk, null if it is none. Not asked on the thread of the game. */
    eu.darkbot.mod.ui.Picture read(String file);

    /** Opens the chat with this already written. */
    void write(String text);

    /** Whether nothing of this player is shown in the chat; the id is the one of the account. */
    boolean muted(String uuid);

    void mute(String uuid, boolean yes);

    /** Writes in the chat; with „/“ in front it is a command. */
    void say(String text);

    /** A line only this player sees, above the hotbar. */
    void message(String text);

    /** Shows one of our windows, null closes it. */
    void show(View view);

    void connect(String address);

    /** Who plays: the name and the id of the account, without dashes or with them. */
    String accountName();

    String accountId();

    /** Plays on as somebody else. Only outside of a world. Done when the next server sees the new account. */
    CompletableFuture<Void> use(Launcher.Session session);

    void copy(String text);

    String pasted();

    /** The click of a button. */
    void clickSound();

    /** Takes a screenshot without anything on it but the world. */
    void cleanShot();

    /** Opens a folder of this profile („screenshots“) in the file manager. */
    void openFolder(String name);
}
