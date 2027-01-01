package eu.darkbot.mod.ui;

import java.util.ArrayDeque;

/** Remembers what was opened, so that all of it can be closed again if something broke off in the middle of a drawing. */
public abstract class OpenCanvas implements Canvas {
    private final ArrayDeque<Boolean> open = new ArrayDeque<>();

    protected abstract void opened();

    protected abstract void closed();

    protected abstract void clipped(float x, float y, float w, float h);

    protected abstract void unclipped();

    @Override
    public final void push() {
        open.push(false);
        opened();
    }

    @Override
    public final void pop() {
        open.pop();
        closed();
    }

    @Override
    public final void clip(float x, float y, float w, float h) {
        open.push(true);
        clipped(x, y, w, h);
    }

    @Override
    public final void unclip() {
        open.pop();
        unclipped();
    }

    @Override
    public final int mark() {
        return open.size();
    }

    @Override
    public final void back(int mark) {
        while (open.size() > mark) {
            if (open.pop()) unclipped();
            else closed();
        }
    }
}
