package eu.darkbot.mod.ui;

/** A small picture of ours, ARGB row by row. The game keeps one texture for each. */
public record Picture(String id, int width, int height, int[] argb) {
    @Override
    public boolean equals(Object o) {
        return o instanceof Picture p && p.id.equals(id);
    }

    @Override
    public int hashCode() {
        return id.hashCode();
    }
}
