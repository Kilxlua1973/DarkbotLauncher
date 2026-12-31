package eu.darkbot.mod.games;

import eu.darkbot.mod.Keys;
import java.util.Random;

public final class GameTests {
    private GameTests() {}

    private static void yes(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }

    public static void all() {
        Snake s = new Snake(new Random(1));
        yes(s.key(Keys.LEFT) && !s.key('Q'), "kennt ihre Tasten");
        s.step();
        yes(!s.over(), "nicht in sich selbst zurück");
        for (int i = 0; i < Snake.SIDE; i++) s.step();
        yes(s.over(), "an der Wand ist Schluss");
        s.restart();
        yes(!s.over() && s.points() == 0, "neu");

        Merge m = new Merge(new Random(1));
        m.field = new int[] {2, 2, 2, 2, 4, 0, 4, 8, 0, 0, 0, 0, 2, 4, 8, 16};
        yes(m.move(-1, 0), "bewegt");
        yes(m.field[0] == 4 && m.field[1] == 4, "jede Zahl nur einmal je Zug");
        yes(m.field[4] == 8 && m.field[5] == 8, "über Lücken hinweg");
        yes(m.points() == 16, "Punkte " + m.points());
        m.field = new int[] {2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2};
        yes(m.over() && !m.move(1, 0), "voll und nichts passt");
        m.field = new int[] {0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0};
        m.move(0, 1);
        yes(m.field[15] == 4, "nach unten");

        Mines b = new Mines(new Random(3));
        b.step(55);
        int mines = 0;
        for (boolean one : b.mine) if (one) mines++;
        yes(mines == Mines.MINES && !b.mine[55] && !b.over(), "der erste Schritt trifft nie");
        for (int i = 0; i < b.mine.length; i++) if (!b.mine[i]) b.step(i);
        yes(b.over() && b.points() == 100 - Mines.MINES, "gewonnen");
        b.restart();
        b.step(0);
        for (int i = 0; i < b.mine.length && !b.over(); i++) if (b.mine[i]) b.step(i);
        yes(b.over(), "getroffen");
    }
}
