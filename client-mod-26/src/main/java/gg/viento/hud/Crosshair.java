package gg.viento.hud;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;

/** Custom crosshair: thin plus with a small gap and a center dot. */
final class Crosshair {
    private Crosshair() {
    }

    static void draw(GuiGraphicsExtractor ctx, Minecraft mc) {
        if (!mc.options.getCameraType().isFirstPerson()) return;
        int cx = ctx.guiWidth() / 2;
        int cy = ctx.guiHeight() / 2;
        int c = HudModule.ACCENT;
        ctx.fill(cx - 6, cy, cx - 2, cy + 1, c);
        ctx.fill(cx + 2, cy, cx + 6, cy + 1, c);
        ctx.fill(cx, cy - 6, cx + 1, cy - 2, c);
        ctx.fill(cx, cy + 2, cx + 1, cy + 6, c);
        ctx.fill(cx, cy, cx + 1, cy + 1, c);
    }
}
