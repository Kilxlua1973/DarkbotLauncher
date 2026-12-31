package eu.darkbot.mod;

import com.google.gson.JsonElement;
import com.google.gson.JsonPrimitive;
import java.util.List;

/** One thing that can be set on a {@link Feature}. What comes from a file is checked, never trusted. */
public abstract sealed class Setting<T> {
    public final String id;
    public final T standard;
    private T value;
    private boolean hidden;

    Setting(String id, T standard) {
        this.id = id;
        this.standard = standard;
        this.value = standard;
    }

    public final T get() {
        return value;
    }

    public final void set(T wanted) {
        value = check(wanted);
        Core.changed();
    }

    public final void reset() {
        set(standard);
    }

    /** Kept in the file, but not in the menu: it is set somewhere else. */
    final void hide() {
        hidden = true;
    }

    public final boolean hidden() {
        return hidden;
    }

    /** The nearest value that is allowed. */
    abstract T check(T wanted);

    abstract JsonElement save();

    /** The value in a file, null if it makes no sense. */
    abstract T read(JsonPrimitive p);

    final void load(JsonElement e) {
        T read = null;
        try {
            if (e != null && e.isJsonPrimitive()) read = read(e.getAsJsonPrimitive());
        } catch (RuntimeException broken) {
            // Written by hand or by another version: the standard is fine.
        }
        value = read == null ? standard : check(read);
    }

    public static final class Toggle extends Setting<Boolean> {
        Toggle(String id, boolean standard) {
            super(id, standard);
        }

        @Override
        Boolean check(Boolean wanted) {
            return wanted;
        }

        @Override
        JsonElement save() {
            return new JsonPrimitive(get());
        }

        @Override
        Boolean read(JsonPrimitive p) {
            return p.isBoolean() ? p.getAsBoolean() : null;
        }
    }

    public static final class Number extends Setting<Double> {
        public final double min;
        public final double max;
        public final double step;
        /** Shown behind the number: „%“, „×“, „s“. */
        public final String unit;

        Number(String id, double standard, double min, double max, double step, String unit) {
            super(id, standard);
            this.min = min;
            this.max = max;
            this.step = step;
            this.unit = unit;
        }

        public int whole() {
            return (int) Math.round(get());
        }

        @Override
        Double check(Double wanted) {
            if (!Double.isFinite(wanted)) return standard;
            double steps = Math.round((wanted - min) / step);
            // Rounded again: 0.1 + 0.2 should be 0.3 in the file and on the screen.
            double v = Math.round((min + steps * step) * 1000) / 1000.0;
            return Math.max(min, Math.min(max, v));
        }

        @Override
        JsonElement save() {
            return new JsonPrimitive(get());
        }

        @Override
        Double read(JsonPrimitive p) {
            return p.isNumber() ? p.getAsDouble() : null;
        }

        public String text() {
            double v = get();
            String number = v == Math.rint(v) ? Long.toString((long) v) : Double.toString(v);
            return number + unit;
        }
    }

    /** A colour with its opacity, ARGB. */
    public static final class Colour extends Setting<Integer> {
        Colour(String id, int standard) {
            super(id, standard);
        }

        @Override
        Integer check(Integer wanted) {
            return wanted;
        }

        @Override
        JsonElement save() {
            return new JsonPrimitive(String.format("#%08X", get()));
        }

        @Override
        Integer read(JsonPrimitive p) {
            return p.isString() ? parse(p.getAsString()) : null;
        }

        /** „#RRGGBB“ or „#AARRGGBB“, null for anything else. */
        public static Integer parse(String s) {
            String hex = s.startsWith("#") ? s.substring(1) : s;
            if (!hex.matches("[0-9a-fA-F]{6}|[0-9a-fA-F]{8}")) return null;
            int v = (int) Long.parseLong(hex, 16);
            return hex.length() == 6 ? v | 0xFF000000 : v;
        }
    }

    /** One of a few words; their names are in the texts as „<feature>.<setting>.<word>“. */
    public static final class Choice extends Setting<String> {
        public final List<String> options;

        Choice(String id, String standard, String... others) {
            super(id, standard);
            var all = new java.util.ArrayList<String>();
            all.add(standard);
            all.addAll(List.of(others));
            this.options = List.copyOf(all);
        }

        public boolean is(String option) {
            return get().equals(option);
        }

        public void next(int by) {
            set(options.get(Math.floorMod(options.indexOf(get()) + by, options.size())));
        }

        @Override
        String check(String wanted) {
            return options.contains(wanted) ? wanted : standard;
        }

        @Override
        JsonElement save() {
            return new JsonPrimitive(get());
        }

        @Override
        String read(JsonPrimitive p) {
            return p.isString() ? p.getAsString() : null;
        }
    }

    public static final class Text extends Setting<String> {
        public final int max;

        Text(String id, String standard, int max) {
            super(id, standard);
            this.max = max;
        }

        @Override
        String check(String wanted) {
            // No line breaks and no control characters: it goes into the chat or onto the screen.
            String clean = wanted.replaceAll("[\\p{Cntrl}\\u00a7]", "");
            return clean.length() > max ? clean.substring(0, max) : clean;
        }

        @Override
        JsonElement save() {
            return new JsonPrimitive(get());
        }

        @Override
        String read(JsonPrimitive p) {
            return p.isString() ? p.getAsString() : null;
        }
    }

    /** A key or mouse button, see {@link Keys}. */
    public static final class Key extends Setting<Integer> {
        Key(String id, int standard) {
            super(id, standard);
        }

        public boolean is(int code) {
            return code != Keys.NONE && get() == code;
        }

        @Override
        Integer check(Integer wanted) {
            return Keys.known(wanted) ? wanted : Keys.NONE;
        }

        @Override
        JsonElement save() {
            return new JsonPrimitive(get());
        }

        @Override
        Integer read(JsonPrimitive p) {
            return p.isNumber() ? p.getAsInt() : null;
        }
    }
}
