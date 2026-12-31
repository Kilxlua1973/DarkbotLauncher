package eu.darkbot.mod.ui;

/** The colours of our windows, the same as in the launcher. */
public record Theme(int back, int panel, int card, int cardOn, int line, int text, int soft, int accent, int primary, int onPrimary, int good, int warn) {
    public static final Theme DARK = new Theme(
        0xF0000000, 0xFF0C0407, 0xFF12070A, 0xFF33060F, 0xFF4A1420, 0xFFF5F1F2, 0xFFADA2A5, 0xFFFF2D46, 0xFFA5122A, 0xFFFFFFFF, 0xFF4ADE80, 0xFFFBBF24);
    public static final Theme LIGHT = new Theme(
        0xF5FBF7F8, 0xFFF3EAEC, 0xFFFFFFFF, 0xFFFFDDE2, 0xFFE0B9C0, 0xFF1B0F12, 0xFF6B565B, 0xFFC4122B, 0xFFC4122B, 0xFFFFFFFF, 0xFF15803D, 0xFFB45309);

    /** `share` of `b` over `a`, 0 to 1. */
    public static int mix(int a, int b, float share) {
        int out = 0;
        for (int shift = 0; shift < 32; shift += 8) {
            int from = a >>> shift & 255;
            int to = b >>> shift & 255;
            out |= Math.round(from + (to - from) * share) << shift;
        }
        return out;
    }

    public static int alpha(int argb, int alpha) {
        return argb & 0xFFFFFF | alpha << 24;
    }

    /** Hue 0 to 360, saturation and brightness 0 to 1. */
    public static int hsb(float hue, float saturation, float brightness) {
        float c = brightness * saturation;
        float h = ((hue % 360) + 360) % 360 / 60;
        float x = c * (1 - Math.abs(h % 2 - 1));
        float m = brightness - c;
        float r = h < 1 || h >= 5 ? c : h < 2 || h >= 4 ? x : 0;
        float g = h < 1 ? x : h < 3 ? c : h < 4 ? x : 0;
        float b = h < 2 ? 0 : h < 3 ? x : h < 5 ? c : x;
        return 0xFF000000 | Math.round((r + m) * 255) << 16 | Math.round((g + m) * 255) << 8 | Math.round((b + m) * 255);
    }

    /** Hue, saturation and brightness of a colour. */
    public static float[] hsb(int argb) {
        float r = (argb >> 16 & 255) / 255f;
        float g = (argb >> 8 & 255) / 255f;
        float b = (argb & 255) / 255f;
        float max = Math.max(r, Math.max(g, b));
        float d = max - Math.min(r, Math.min(g, b));
        float h = d == 0 ? 0 : max == r ? ((g - b) / d + 6) % 6 : max == g ? (b - r) / d + 2 : (r - g) / d + 4;
        return new float[] {h * 60, max == 0 ? 0 : d / max, max};
    }
}
