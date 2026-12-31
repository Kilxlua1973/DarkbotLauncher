package eu.darkbot.mod.hud;

/** Where something is on the screen, in GUI units. */
public record Box(float x, float y, float w, float h) {
    public boolean has(float px, float py) {
        return px >= x && py >= y && px < x + w && py < y + h;
    }
}
