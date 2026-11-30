package gg.viento.hud;

import net.minecraft.client.MinecraftClient;
import net.minecraft.client.font.TextRenderer;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.text.Text;

/** A toggleable feature. HUD modules draw a small box at (x, y) that can be moved in the editor. */
public abstract class HudModule {
    public static final int BG = 0x90101820;
    public static final int TEXT = 0xFFE6EDF3;
    public static final int ACCENT = 0xFF3EC5E8;
    public static final int MUTED = 0xFF8B98A8;

    public final String id;
    /** "hud", "pvp" or "util" (menu filter tabs). */
    public final String category;
    public boolean enabled;
    /** Only available when the launcher runs in Normal performance mode. */
    public boolean normalOnly;
    public int x;
    public int y;
    /** Size of the last rendered box (used by the editor for dragging). */
    public int w;
    public int h;

    protected HudModule(String id, String category, boolean enabled, int x, int y) {
        this.id = id;
        this.category = category;
        this.enabled = enabled;
        this.x = x;
        this.y = y;
    }

    /** Marks the module as Normal-mode only (builder style, used in Modules). */
    public HudModule normal() {
        this.normalOnly = true;
        return this;
    }

    /** Not allowed on servers with strict rules (e.g. Hypixel bans reach display and auto-sprint). */
    public boolean restricted;

    public HudModule restricted() {
        this.restricted = true;
        return this;
    }

    /** True when the current server forbids this module. */
    public boolean blockedHere() {
        return restricted && Modules.onStrictServer;
    }

    /** Enabled by the player, allowed in the current performance mode and on the current server. */
    public boolean active() {
        return enabled && !(normalOnly && Modules.lightMode) && !blockedHere();
    }

    public Text name() {
        return Text.translatable("module.viento-hud." + id);
    }

    /** Short icon text shown on the menu card. */
    public abstract String icon();

    /** False for modules without anything on screen (zoom, toggle sprint). */
    public boolean hasHud() {
        return true;
    }

    /** 0 = light, 1 = may cost some FPS. Shown as a warning in the menu. */
    public int impact() {
        return 0;
    }

    public void tick(MinecraftClient mc) {
    }

    public abstract void render(DrawContext ctx, MinecraftClient mc);

    /** Draws one line of text in the standard Viento box and records the size. */
    protected void box(DrawContext ctx, TextRenderer tr, String text) {
        int width = tr.getWidth(text) + 8;
        int height = tr.fontHeight + 6;
        ctx.fill(x, y, x + width, y + height, BG);
        ctx.fill(x, y, x + 2, y + height, ACCENT);
        ctx.drawText(tr, text, x + 5, y + 4, TEXT, true);
        w = width;
        h = height;
    }
}
