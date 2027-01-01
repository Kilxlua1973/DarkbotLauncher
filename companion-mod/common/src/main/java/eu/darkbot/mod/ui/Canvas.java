package eu.darkbot.mod.ui;

/** Where everything of ours is drawn. Lengths are GUI units of the game, colours ARGB. */
public interface Canvas {
    int width();

    int height();

    /** Pixels of the screen per GUI unit. */
    int pixels();

    void fill(float x, float y, float w, float h, int argb);

    void text(String s, float x, float y, int argb, boolean shadow);

    int textWidth(String s);

    void push();

    void pop();

    void move(float x, float y);

    void scale(float factor);

    /** Nothing outside of it is drawn until {@link #unclip}. Follows moves and scales. */
    void clip(float x, float y, float w, float h);

    void unclip();

    /** How much is open at the moment. */
    int mark();

    /** Closes everything that was opened since {@link #mark}. */
    void back(int mark);

    /** An item with its bar of wear and its number, 16 × 16. */
    void item(Object stack, float x, float y);

    /** A picture of the game (the icon of an effect). */
    void sprite(Object sprite, float x, float y, float size);

    void picture(Picture picture, float x, float y, float w, float h, int tint);

    /** The face of a player, from their skin; the standard one as long as it is not loaded. */
    void face(String uuid, float x, float y, float size);

    default void frame(float x, float y, float w, float h, int argb) {
        fill(x, y, w, 1, argb);
        fill(x, y + h - 1, w, 1, argb);
        fill(x, y + 1, 1, h - 2, argb);
        fill(x + w - 1, y + 1, 1, h - 2, argb);
    }
}
