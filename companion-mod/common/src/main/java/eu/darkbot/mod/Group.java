package eu.darkbot.mod;

/** Where a feature stands in the menu. */
public enum Group {
    HUD,
    PARTS,
    VIEW,
    COMFORT;

    public String id() {
        return name().toLowerCase(java.util.Locale.ROOT);
    }
}
