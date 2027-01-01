package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.Hidden;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import net.minecraft.ChatFormatting;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.network.chat.Style;
import net.minecraft.util.FormattedCharSequence;

/** Replaces in what the game shows what a stream must not show: names and the address of the server. */
public final class Names {
    private static final long FRESH = 50;
    private static Hidden hides;
    private static long asked;

    private Names() {}

    /** Every character with its own look: a name may be written in many colours. */
    private static final class Line {
        final StringBuilder text = new StringBuilder();
        final List<Style> styles = new ArrayList<>();

        void add(int codePoint, Style style) {
            text.appendCodePoint(codePoint);
            while (styles.size() < text.length()) styles.add(style);
        }

        /** „§a“ in the middle of a text changes its look and is not to be seen. */
        void add(String part, Style style) {
            Style now = style;
            for (int i = 0; i < part.length(); i++) {
                char c = part.charAt(i);
                if (c != ChatFormatting.PREFIX_CODE) {
                    text.append(c);
                    styles.add(now);
                    continue;
                }
                if (++i == part.length()) break;
                ChatFormatting code = ChatFormatting.getByCode(part.charAt(i));
                if (code != null) now = code == ChatFormatting.RESET ? style : now.applyLegacyFormat(code);
            }
        }
    }

    private static boolean works() {
        return Hooks.active() && Features.STREAMER.on();
    }

    private static List<Hidden.Span> in(String text) {
        long now = System.currentTimeMillis();
        if (hides == null || now - asked > FRESH) {
            asked = now;
            Hidden fresh = Features.STREAMER.hides(Core.game());
            if (hides == null || !hides.same(fresh)) hides = fresh;
        }
        return hides.in(text);
    }

    /** For what has a life of its own: lines of the chat, names over heads. */
    public static Component clean(Component text) {
        if (text == null || !works()) return text;
        return Core.guard(Features.STREAMER, () -> replaced(text), text);
    }

    private static Component replaced(Component text) {
        Line line = new Line();
        text.visitWithoutResult((style, part) -> {
            line.add(part, style);
            return Optional.empty();
        }, Style.EMPTY);
        List<Hidden.Span> spans = in(line.text.toString());
        if (spans.isEmpty()) return text;
        MutableComponent out = Component.empty();
        int at = 0;
        for (Hidden.Span s : spans) {
            pieces(out, line, at, s.from());
            // The real name would stand in what appears under the mouse too.
            out.append(Component.literal(s.instead()).setStyle(line.styles.get(s.from()).withHoverEvent(null).withClickEvent(null).withInsertion(null)));
            at = s.to();
        }
        pieces(out, line, at, line.text.length());
        return out;
    }

    private static void pieces(MutableComponent out, Line line, int from, int to) {
        for (int i = from; i < to; ) {
            int end = i + 1;
            while (end < to && line.styles.get(end).equals(line.styles.get(i))) end++;
            out.append(Component.literal(line.text.substring(i, end)).setStyle(line.styles.get(i)));
            i = end;
        }
    }

    /** For every line of text on the way to the screen: titles, boss bars, windows, our own menu. */
    public static FormattedCharSequence clean(FormattedCharSequence text) {
        if (text == null || !works()) return text;
        return Core.guard(Features.STREAMER, () -> replaced(text), text);
    }

    private static FormattedCharSequence replaced(FormattedCharSequence text) {
        Line line = new Line();
        text.accept((place, style, codePoint) -> {
            line.add(codePoint, style);
            return true;
        });
        List<Hidden.Span> spans = in(line.text.toString());
        if (spans.isEmpty()) return text;
        List<FormattedCharSequence> out = new ArrayList<>();
        int at = 0;
        for (Hidden.Span s : spans) {
            pieces(out, line, at, s.from());
            out.add(FormattedCharSequence.forward(s.instead(), line.styles.get(s.from())));
            at = s.to();
        }
        pieces(out, line, at, line.text.length());
        return FormattedCharSequence.composite(out);
    }

    private static void pieces(List<FormattedCharSequence> out, Line line, int from, int to) {
        for (int i = from; i < to; ) {
            int end = i + 1;
            while (end < to && line.styles.get(end).equals(line.styles.get(i))) end++;
            out.add(FormattedCharSequence.forward(line.text.substring(i, end), line.styles.get(i)));
            i = end;
        }
    }
}
