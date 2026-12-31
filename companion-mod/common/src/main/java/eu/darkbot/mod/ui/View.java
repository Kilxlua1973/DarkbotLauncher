package eu.darkbot.mod.ui;

/** What a window of ours shows. The game's part passes on the mouse and the keys through {@link Ui}. */
public interface View {
    /** Behind everything else, in GUI units instead of the measures of {@link Ui}. */
    default void behind(Canvas c) {}

    void draw(Ui ui);

    /** A key nobody in the window wanted. True: used. Esc closes the window otherwise. */
    default boolean key(Ui ui, int code) {
        return false;
    }

    /** The wheel, where nothing can be scrolled. */
    default boolean scrolled(Ui ui, double by) {
        return false;
    }

    default void closed() {}
}
