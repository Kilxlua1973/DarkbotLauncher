package eu.darkbot.mod.mc;

import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import java.util.Map;
import java.util.Optional;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.network.chat.Style;

/** Replaces in what the game shows what a stream must not show: names and the address of the server. */
public final class Names {
    private static Map<String, String> hides = Map.of();
    private static long asked;

    private Names() {}

    public static Component clean(Component text) {
        if (text == null || !Hooks.active() || !Features.STREAMER.on()) return text;
        return Core.guard(Features.STREAMER, () -> replaced(text), text);
    }

    private static Component replaced(Component text) {
        long now = System.currentTimeMillis();
        if (now - asked > 500) {
            asked = now;
            hides = Features.STREAMER.hides(Core.game());
        }
        String all = text.getString();
        if (hides.keySet().stream().noneMatch(all::contains)) return text;
        MutableComponent out = Component.empty();
        text.visitWithoutResult((style, part) -> {
            String clean = part;
            for (Map.Entry<String, String> e : hides.entrySet()) clean = clean.replace(e.getKey(), e.getValue());
            // The real name would stand in what appears under the mouse too.
            out.append(Component.literal(clean).setStyle(clean.equals(part) ? style : style.withHoverEvent(null).withInsertion(null)));
            return Optional.empty();
        }, Style.EMPTY);
        return out;
    }
}
