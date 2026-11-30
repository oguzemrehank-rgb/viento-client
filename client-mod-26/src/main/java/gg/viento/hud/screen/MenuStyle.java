package gg.viento.hud.screen;

import com.google.gson.JsonObject;

/** Look of the module menu: opacity, color tint and size (saved in viento-hud.json under "_menu"). */
public final class MenuStyle {
    /** Always the clear (transparent) look (user decision 2026-11-30). 0 = glass, 1 = clear, 2 = dark. */
    public static final int look = 1;
    /** Index into TINTS. */
    public static int tint = 0;
    /** Always compact (user decision 2026-11-30). */
    public static final boolean large = false;

    static final String[] LOOK_KEYS = {"glass", "clear", "dark"};
    static final String[] TINT_KEYS = {"grey", "navy", "purple", "wine", "green"};
    /** Panel base colors (RGB) per tint. */
    private static final int[] TINTS = {0x1C1E22, 0x141C2E, 0x231A30, 0x2E171C, 0x15261D};
    private static final int[] PANEL_ALPHA = {0xC0, 0x55, 0xF2};
    private static final int[] CARD = {0x50000000, 0x30000000, 0};

    private MenuStyle() {
    }

    static int panel() {
        return (PANEL_ALPHA[look] << 24) | TINTS[tint];
    }

    static int side() {
        return look == 1 ? 0x30000000 : 0x60000000 | (TINTS[tint] & 0xFFFFFF) / 2;
    }

    static int card() {
        return look == 2 ? 0xFF000000 | brighten(TINTS[tint], 14) : CARD[look];
    }

    static int cardHover() {
        return look == 2 ? 0xFF000000 | brighten(TINTS[tint], 26) : (look == 1 ? 0x55000000 : 0x78000000);
    }

    private static int brighten(int rgb, int by) {
        int r = Math.min(255, ((rgb >> 16) & 0xFF) + by);
        int g = Math.min(255, ((rgb >> 8) & 0xFF) + by);
        int b = Math.min(255, (rgb & 0xFF) + by);
        return (r << 16) | (g << 8) | b;
    }

    public static void read(JsonObject o) {
        if (o.has("tint")) tint = Math.floorMod(o.get("tint").getAsInt(), TINT_KEYS.length);
    }

    public static JsonObject write() {
        JsonObject o = new JsonObject();
        o.addProperty("tint", tint);
        return o;
    }
}
