package eu.darkbot.mod.mc;

import eu.darkbot.mod.Keys;

/** Minecraft 26.4 counts keys by their place on the keyboard (SDL), our settings by the codes of GLFW, as all versions before. */
public final class Codes {
    private static final int[] OURS = new int[256];
    private static final int[] THEIRS = new int[400];

    static {
        for (int i = 0; i < 26; i++) pair(4 + i, 'A' + i);
        for (int i = 0; i < 9; i++) pair(30 + i, '1' + i);
        pair(39, '0');
        int[] named = {
            40, 257, 41, 256, 42, 259, 43, 258, 44, 32, 45, 45, 46, 61, 47, 91, 48, 93, 49, 92, 50, 161, 51, 59, 52, 39, 53, 96, 54, 44,
            55, 46, 56, 47, 57, 280, 70, 283, 71, 281, 72, 284, 73, 260, 74, 268, 75, 266, 76, 261, 77, 269, 78, 267, 79, 262, 80, 263,
            81, 264, 82, 265, 83, 282, 84, 331, 85, 332, 86, 333, 87, 334, 88, 335, 98, 320, 99, 330, 100, 162, 101, 348, 103, 336,
            224, 341, 225, 340, 226, 342, 227, 343, 228, 345, 229, 344, 230, 346, 231, 347};
        for (int i = 0; i < named.length; i += 2) pair(named[i], named[i + 1]);
        for (int i = 0; i < 12; i++) pair(58 + i, 290 + i);
        for (int i = 0; i < 12; i++) pair(104 + i, 302 + i);
        for (int i = 0; i < 9; i++) pair(89 + i, 321 + i);
    }

    private Codes() {}

    private static void pair(int theirs, int ours) {
        OURS[theirs] = ours;
        THEIRS[ours] = theirs;
    }

    /** {@link Keys#NONE} if we do not know it. */
    public static int ofKey(int theirs) {
        return theirs >= 0 && theirs < OURS.length ? OURS[theirs] : Keys.NONE;
    }

    /** 0 if they do not know it. */
    static int toKey(int ours) {
        return ours >= 0 && ours < THEIRS.length ? THEIRS[ours] : 0;
    }

    /** 0 left, 1 right, 2 middle; theirs: 1 left, 2 middle, 3 right. */
    static int ofButton(int theirs) {
        return switch (theirs) {
            case 1 -> 0;
            case 3 -> 1;
            default -> theirs == 2 ? 2 : theirs - 1;
        };
    }

    static int toButton(int ours) {
        return switch (ours) {
            case 0 -> 1;
            case 1 -> 3;
            default -> ours == 2 ? 2 : ours + 1;
        };
    }
}
