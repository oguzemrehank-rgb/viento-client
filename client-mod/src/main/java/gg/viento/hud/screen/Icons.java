package gg.viento.hud.screen;

import java.util.HashMap;
import java.util.Map;

/**
 * Slots in textures/gui/icons.png (white line icons, Lucide - ISC license).
 * Order must match ICONS in client-mod-26/icons/make-atlas.mjs.
 */
final class Icons {
    static final int CELL = 64;
    static final int COLS = 8;
    static final int TEX_W = 512;
    static final int TEX_H = 320;

    private static final String[] ORDER = {
        "fps", "cps", "coords", "direction", "armor", "effects", "ping", "memory",
        "server", "zoom", "togglesprint", "fullbright", "hidebossbar", "hidescoreboard", "keystrokes", "combo",
        "reach", "speed", "clock", "day", "items", "light", "saturation", "session",
        "packs", "crosshair", "chattime", "health", "biome", "cooldowns", "togglesneak", "nohurtcam",
        "stopwatch", "tnt", "yawpitch", "entities", "_gear", "_search",
    };
    private static final Map<String, Integer> SLOT = new HashMap<>();

    static {
        for (int i = 0; i < ORDER.length; i++) SLOT.put(ORDER[i], i);
    }

    private Icons() {
    }

    /** Slot index, or -1 when the module has no icon. */
    static int slot(String id) {
        if (id.equals("timer")) id = "stopwatch";
        if (id.equals("clock2")) id = "clock";
        return SLOT.getOrDefault(id, -1);
    }
}
