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
    /** Size of the last rendered box (used by the editor for dragging), unscaled. */
    public int w;
    public int h;

    // ---- per-module style (saved in config)
    /** Text color index into COLORS. */
    public int color = 0;
    public boolean background = true;
    public boolean shadow = true;
    public boolean brackets = false;
    public boolean chroma = false;
    /** 0.5 .. 2.0 */
    public float scale = 1.0f;
    /** Time zone for clock modules ("" = local), null = module has no zone setting. */
    public String zone = null;

    public static final int[] COLORS = {
        0xFFE6EDF3, 0xFF3EC5E8, 0xFF7C8CFF, 0xFF3DDC97, 0xFFF5B546, 0xFFFF6B8B, 0xFFB57CFF, 0xFFFFFFFF
    };

    /** Text color for this module (animated when chroma is on). */
    public int textColor() {
        if (chroma) {
            float hue = (System.currentTimeMillis() % 4000L) / 4000f;
            return 0xFF000000 | (java.awt.Color.HSBtoRGB(hue, 0.6f, 1f) & 0xFFFFFF);
        }
        return COLORS[Math.floorMod(color, COLORS.length)];
    }

    /** Applies the module's scale around its top-left corner, renders, restores. */
    public void renderScaled(DrawContext ctx, MinecraftClient mc) {
        if (scale == 1.0f) {
            render(ctx, mc);
            return;
        }
        ctx.getMatrices().push();
        ctx.getMatrices().translate(x, y, 0);
        ctx.getMatrices().scale(scale, scale, 1);
        ctx.getMatrices().translate(-x, -y, 0);
        render(ctx, mc);
        ctx.getMatrices().pop();
    }

    /** On-screen size including scale (for dragging). */
    public int screenW() {
        return Math.round(Math.max(w, 10) * scale);
    }

    public int screenH() {
        return Math.round(Math.max(h, 10) * scale);
    }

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
        if (brackets) text = "[" + text + "]";
        int width = tr.getWidth(text) + 8;
        int height = tr.fontHeight + 6;
        if (background) {
            ctx.fill(x, y, x + width, y + height, BG);
        }
        ctx.drawText(tr, text, x + 5, y + 4, textColor(), shadow);
        w = width;
        h = height;
    }
}
