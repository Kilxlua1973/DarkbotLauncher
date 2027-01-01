package eu.darkbot.mod.ui;

/** Our sign beside the own name: a spark between two bright ends. Thirteen dots wide, nine high. */
public final class Badge {
    private static final String[] DOTS = {
        ".........kkkk",
        "....kkk..kwwk",
        "...kkhkkkkwwk",
        "..kkbkbkkbkkk",
        "kkkbkkbkbkk..",
        "kwwkkkkbkk...",
        "kwwk..kkk....",
        "kkkk.........",
        ".............",
    };
    public static final int WIDTH = 13;
    public static final int HEIGHT = 9;
    public static final Picture PICTURE = new Picture("badge", WIDTH, HEIGHT, dots());

    private Badge() {}

    private static int[] dots() {
        int[] argb = new int[WIDTH * HEIGHT];
        for (int y = 0; y < HEIGHT; y++) {
            for (int x = 0; x < WIDTH; x++) {
                argb[y * WIDTH + x] = switch (DOTS[y].charAt(x)) {
                    case 'k' -> 0xFF0B0305;
                    case 'h' -> 0xFFE03A53;
                    case 'b' -> 0xFFFF2D46;
                    case 'w' -> 0xFFFFC8CE;
                    default -> 0;
                };
            }
        }
        return argb;
    }
}
