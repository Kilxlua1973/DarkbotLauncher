package eu.darkbot.mod;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Something that can be switched on and off in the menu. Name and text: „<id>“ and „<id>.text“ in the texts. */
public class Feature {
    public final Group group;
    public final String id;
    private final boolean standard;
    private final List<Setting<?>> settings = new ArrayList<>();
    private boolean on;
    private boolean careful;
    private boolean faulty;
    private boolean ready = true;

    public Feature(Group group, String id, boolean standard) {
        this.group = group;
        this.id = id;
        this.standard = standard;
        this.on = standard;
    }

    /** On, and the whole mod is on too. What the game asks. */
    public final boolean on() {
        return on && ready && !faulty && Core.on();
    }

    /** What the switch in the menu shows. */
    public final boolean chosen() {
        return on;
    }

    public final void set(boolean on) {
        this.on = on;
        faulty = false;
        Core.changed();
    }

    public final List<Setting<?>> settings() {
        return Collections.unmodifiableList(settings);
    }

    /** What stands in the menu. */
    public final List<Setting<?>> shown() {
        return settings.stream().filter(s -> !s.hidden()).toList();
    }

    /** Some servers forbid it: the menu says so. */
    public final boolean careful() {
        return careful;
    }

    /** Whether this Minecraft version has it. What is not there does not stand in the menu either. */
    public final boolean ready() {
        return ready;
    }

    final void ready(boolean ready) {
        this.ready = ready;
    }

    /** It went wrong and rests, until it is switched on again or the game starts anew. */
    public final boolean faulty() {
        return faulty;
    }

    final void fault() {
        faulty = true;
    }

    public Feature markCareful() {
        careful = true;
        return this;
    }

    protected final Setting.Toggle toggle(String id, boolean standard) {
        return add(new Setting.Toggle(id, standard));
    }

    protected final Setting.Number number(String id, double standard, double min, double max, double step, String unit) {
        return add(new Setting.Number(id, standard, min, max, step, unit));
    }

    protected final Setting.Colour colour(String id, int standard) {
        return add(new Setting.Colour(id, standard));
    }

    protected final Setting.Choice choice(String id, String standard, String... others) {
        return add(new Setting.Choice(id, standard, others));
    }

    protected final Setting.Text text(String id, String standard, int max) {
        return add(new Setting.Text(id, standard, max));
    }

    protected final Setting.Key key(String id, int standard) {
        return add(new Setting.Key(id, standard));
    }

    private <S extends Setting<?>> S add(S setting) {
        settings.add(setting);
        return setting;
    }

    public void reset() {
        on = standard;
        faulty = false;
        settings.forEach(Setting::reset);
        Core.changed();
    }

    protected JsonObject save() {
        JsonObject o = new JsonObject();
        o.addProperty("on", on);
        if (!settings.isEmpty()) {
            JsonObject set = new JsonObject();
            for (Setting<?> s : settings) set.add(s.id, s.save());
            o.add("set", set);
        }
        return o;
    }

    /** Null or incomplete: the standard for what is missing. */
    protected void load(JsonObject o) {
        JsonElement was = o == null ? null : o.get("on");
        on = was != null && was.isJsonPrimitive() && was.getAsJsonPrimitive().isBoolean() ? was.getAsBoolean() : standard;
        JsonObject set = o != null && o.get("set") instanceof JsonObject s ? s : new JsonObject();
        for (Setting<?> s : settings) s.load(set.get(s.id));
    }

    /** A key was pressed or let go while no window is open. True: nobody else gets it. */
    protected boolean key(int code, boolean down) {
        return false;
    }

    protected void tick(Game game) {}
}
