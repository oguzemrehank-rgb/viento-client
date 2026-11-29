package gg.viento.hud.screen;

import gg.viento.hud.Config;
import gg.viento.hud.HudModule;
import gg.viento.hud.Modules;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.text.Text;

/** Drag enabled HUD modules to new positions. Positions are saved when the screen closes. */
public class EditScreen extends Screen {
    private final Screen parent;
    private HudModule dragging;
    private int offX;
    private int offY;

    public EditScreen(Screen parent) {
        super(Text.translatable("viento-hud.menu.edit"));
        this.parent = parent;
    }

    @Override
    public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        ctx.fill(0, 0, width, height, 0x60000000);
        for (HudModule m : Modules.ALL) {
            if (!m.active() || !m.hasHud()) continue;
            m.render(ctx, client);
            int color = m == dragging ? HudModule.ACCENT : 0x803EC5E8;
            int x2 = m.x + Math.max(m.w, 10);
            int y2 = m.y + Math.max(m.h, 10);
            ctx.fill(m.x - 1, m.y - 1, x2 + 1, m.y, color);
            ctx.fill(m.x - 1, y2, x2 + 1, y2 + 1, color);
            ctx.fill(m.x - 1, m.y, m.x, y2, color);
            ctx.fill(x2, m.y, x2 + 1, y2, color);
        }
        Text hint = Text.translatable("viento-hud.edit.hint");
        ctx.drawText(textRenderer, hint, (width - textRenderer.getWidth(hint)) / 2, height - 20, HudModule.TEXT, true);
    }

    @Override
    public boolean mouseClicked(double mx, double my, int button) {
        for (int i = Modules.ALL.size() - 1; i >= 0; i--) {
            HudModule m = Modules.ALL.get(i);
            if (!m.active() || !m.hasHud()) continue;
            if (mx >= m.x && mx < m.x + Math.max(m.w, 10) && my >= m.y && my < m.y + Math.max(m.h, 10)) {
                dragging = m;
                offX = (int) mx - m.x;
                offY = (int) my - m.y;
                return true;
            }
        }
        return super.mouseClicked(mx, my, button);
    }

    @Override
    public boolean mouseDragged(double mx, double my, int button, double dx, double dy) {
        if (dragging != null) {
            dragging.x = Math.max(0, Math.min(width - Math.max(dragging.w, 10), (int) mx - offX));
            dragging.y = Math.max(0, Math.min(height - Math.max(dragging.h, 10), (int) my - offY));
            return true;
        }
        return super.mouseDragged(mx, my, button, dx, dy);
    }

    @Override
    public boolean mouseReleased(double mx, double my, int button) {
        dragging = null;
        return super.mouseReleased(mx, my, button);
    }

    @Override
    public void close() {
        Config.save();
        client.setScreen(parent);
    }

    @Override
    public boolean shouldPause() {
        return false;
    }
}
