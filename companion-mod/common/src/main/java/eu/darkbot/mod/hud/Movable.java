package eu.darkbot.mod.hud;

import eu.darkbot.mod.Feature;

/** What the editor can move and make bigger. */
public interface Movable {
    Feature feature();

    /** Where it is now, null if it is not to be seen. */
    Box box(int width, int height);

    void moveTo(float x, float y, int width, int height);

    void resize(double percent);

    double percent();
}
