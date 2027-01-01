package eu.darkbot.mod;

import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

/** Key codes as GLFW counts them; mouse buttons follow from {@link #MOUSE} on. */
public final class Keys {
    public static final int NONE = 0;
    public static final int ESCAPE = 256;
    public static final int ENTER = 257;
    public static final int TAB = 258;
    public static final int BACKSPACE = 259;
    public static final int DELETE = 261;
    public static final int RIGHT = 262;
    public static final int LEFT = 263;
    public static final int DOWN = 264;
    public static final int UP = 265;
    public static final int KEYPAD_ENTER = 335;
    public static final int LEFT_SHIFT = 340;
    public static final int LEFT_CONTROL = 341;
    public static final int LEFT_ALT = 342;
    public static final int RIGHT_SHIFT = 344;
    /** Left mouse button; right is one more, middle two more. */
    public static final int MOUSE = 1000;

    /** German and English, with a „|“ between them where they differ. */
    private static final Map<Integer, String> NAMES = new HashMap<>();

    static {
        String[] named = {
            "256=Esc", "257=Enter", "258=Tab", "259=⌫", "260=Einfg|Ins", "261=Entf|Del", "262=→", "263=←", "264=↓", "265=↑",
            "266=Bild ↑|Page ↑", "267=Bild ↓|Page ↓", "268=Pos1|Home", "269=Ende|End", "280=Feststell|Caps", "281=Rollen|Scroll",
            "282=Num", "283=Druck|Print", "284=Pause", "334=Num +", "335=Num Enter", "331=Num /", "332=Num *", "333=Num -", "330=Num ,|Num .",
            "340=Shift", "341=Strg|Ctrl", "342=Alt", "343=Super", "344=Shift rechts|Right Shift", "345=Strg rechts|Right Ctrl",
            "346=Alt Gr", "347=Super rechts|Right Super", "348=Menü|Menu", "32=Leertaste|Space", "1000=Maus links|Left mouse",
            "1001=Maus rechts|Right mouse", "1002=Mausrad|Wheel",
        };
        for (String entry : named) {
            int cut = entry.indexOf('=');
            NAMES.put(Integer.parseInt(entry.substring(0, cut)), entry.substring(cut + 1));
        }
        for (int i = 0; i < 25; i++) NAMES.put(290 + i, "F" + (i + 1));
        for (int i = 0; i < 10; i++) NAMES.put(320 + i, "Num " + i);
        for (int i = 3; i < 8; i++) NAMES.put(MOUSE + i, "Maus " + (i + 1) + "|Mouse " + (i + 1));
    }

    private Keys() {}

    static boolean known(int code) {
        return code == NONE || (code >= 32 && code <= 348) || (code >= MOUSE && code < MOUSE + 8);
    }

    /** What is written on the key. `layout`: the letter on this keyboard, null if unknown. */
    public static String name(int code, String layout) {
        if (code == NONE) return "–";
        String named = NAMES.get(code);
        if (named != null) {
            int cut = named.indexOf('|');
            return cut < 0 ? named : Texts.german() ? named.substring(0, cut) : named.substring(cut + 1);
        }
        if (layout != null && !layout.isBlank()) return layout.toUpperCase(Locale.ROOT);
        return code > 32 && code < 97 ? String.valueOf((char) code) : "#" + code;
    }
}
