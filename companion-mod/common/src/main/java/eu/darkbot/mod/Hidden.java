package eu.darkbot.mod;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** Finds in a text what a stream must not show, however it is written: „PLAY.Example.net“ or „ᴇxᴀᴍᴘʟᴇ.ɴᴇᴛ“. */
public final class Hidden {
    /** `from` and `to` count characters of the text; `instead` stands there then. */
    public record Span(int from, int to, String instead) {}

    /** `folded`: what is looked for; `address`: what stands before it („store.“) and a port behind it go too. */
    record Word(String folded, String instead, boolean address) {}

    private static final String SMALL = "ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘꞯʀꜱᴛᴜᴠᴡxʏᴢ";
    private static final int REMEMBERED = 2000;
    /** So short names only count on their own: „Max“ must not break „Maximum“. */
    private static final int SHORT = 4;

    private final List<Word> words;
    private final Map<String, List<Span>> known = new HashMap<>();

    Hidden(List<Word> words) {
        this.words = List.copyOf(words);
    }

    public boolean same(Hidden other) {
        return words.equals(other.words);
    }

    static Word name(String name, String instead) {
        return new Word(folded(name), instead, false);
    }

    /** Null: there is nothing to hide, as with „localhost“. */
    static Word address(String server) {
        String host = folded(server).replaceFirst(":\\d+$", "").replaceFirst("\\.$", "");
        if (host.length() < 4 || host.equals("localhost")) return null;
        if (host.indexOf('.') < 0) return new Word(host, "•••", false);
        return new Word(main(host), "•••", true);
    }

    /** „example.net“ of „play.eu.example.net“, „example.co.uk“ of „play.example.co.uk“; an address of numbers stays whole. */
    private static String main(String host) {
        String[] parts = host.split("\\.");
        if (parts.length < 3 || parts[parts.length - 1].matches("\\d+")) return host;
        boolean two = parts[parts.length - 1].length() == 2 && parts[parts.length - 2].length() <= 3;
        int keep = Math.min(parts.length, two ? 3 : 2);
        return String.join(".", List.of(parts).subList(parts.length - keep, parts.length));
    }

    /** As long as before, so that places in it are places in the text. */
    static String folded(String text) {
        char[] all = text.toCharArray();
        for (int i = 0; i < all.length; i++) {
            int small = all[i] > 127 ? SMALL.indexOf(all[i]) : -1;
            all[i] = small >= 0 ? (char) ('a' + small) : Character.toLowerCase(all[i]);
        }
        return new String(all);
    }

    private static boolean inName(String text, int at) {
        return at >= 0 && at < text.length() && (Character.isLetterOrDigit(text.charAt(at)) || text.charAt(at) == '_');
    }

    private static boolean inHost(char c) {
        return c >= 'a' && c <= 'z' || c >= '0' && c <= '9' || c == '-' || c == '.';
    }

    /** In their order, none over another. */
    public List<Span> in(String text) {
        List<Span> before = known.get(text);
        if (before != null) return before;
        List<Span> found = look(text);
        if (known.size() >= REMEMBERED) known.clear();
        known.put(text, found);
        return found;
    }

    private List<Span> look(String text) {
        String folded = folded(text);
        List<Span> found = new ArrayList<>();
        for (Word w : words) {
            for (int at = folded.indexOf(w.folded); at >= 0; at = folded.indexOf(w.folded, at + 1)) {
                int from = at;
                int to = at + w.folded.length();
                if (w.address) {
                    // „notexample.net“ is another one.
                    if (from > 0 && inHost(folded.charAt(from - 1)) && folded.charAt(from - 1) != '.') continue;
                    while (from > 0 && inHost(folded.charAt(from - 1))) from--;
                    int port = to;
                    if (port < folded.length() && folded.charAt(port) == ':') {
                        port++;
                        while (port < folded.length() && Character.isDigit(folded.charAt(port))) port++;
                        if (port > to + 1) to = port;
                    }
                } else if (w.folded.length() <= SHORT && (inName(folded, from - 1) || inName(folded, to))) {
                    continue;
                }
                if (replacedAlready(folded, from, to, w)) continue;
                Span one = new Span(from, to, w.instead);
                if (found.stream().noneMatch(s -> s.from < one.to && one.from < s.to)) found.add(one);
            }
        }
        found.sort(Comparator.comparingInt(Span::from));
        return List.copyOf(found);
    }

    /** What stands there instead may have the name in it: „Max“ and „MaxLive“. Once is enough. */
    private boolean replacedAlready(String folded, int from, int to, Word w) {
        String instead = folded(w.instead);
        int inside = instead.indexOf(w.folded);
        if (w.address || inside < 0 || instead.length() == w.folded.length()) return false;
        return from >= inside && folded.startsWith(instead, from - inside);
    }

    /** The whole text with everything replaced. */
    public String clean(String text) {
        StringBuilder out = new StringBuilder();
        int at = 0;
        for (Span s : in(text)) {
            out.append(text, at, s.from).append(s.instead);
            at = s.to;
        }
        return out.append(text, at, text.length()).toString();
    }

    @Override
    public String toString() {
        return String.format(Locale.ROOT, "%d words", words.size());
    }
}
