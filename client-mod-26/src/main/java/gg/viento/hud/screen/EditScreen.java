package gg.viento.hud.screen;

import gg.viento.hud.Config;
import gg.viento.hud.HudModule;
import gg.viento.hud.Modules;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/** Drag enabled HUD modules to new positions. Positions are saved when the screen closes. */
public class EditScreen extends Screen {
    private final Screen parent;
    private HudModule dragging;
    private int offX;
    private int offY;

    public EditScreen(Screen parent) {
        super(Component.translatable("viento-hud.menu.edit"));
        this.parent = parent;
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor ctx, int mouseX, int mouseY, float delta) {
        ctx.fill(0, 0, width, height, 0x60000000);
        for (HudModule m : Modules.ALL) {
            if (!m.active() || !m.hasHud()) continue;
            m.renderScaled(ctx, minecraft);
            int color = m == dragging ? HudModule.ACCENT : 0x803EC5E8;
            int x2 = m.x + m.screenW();
            int y2 = m.y + m.screenH();
            ctx.fill(m.x - 1, m.y - 1, x2 + 1, m.y, color);
            ctx.fill(m.x - 1, y2, x2 + 1, y2 + 1, color);
            ctx.fill(m.x - 1, m.y, m.x, y2, color);
            ctx.fill(x2, m.y, x2 + 1, y2, color);
        }
        Component hint = Component.translatable("viento-hud.edit.hint");
        ctx.text(font, hint, (width - font.width(hint)) / 2, height - 20, HudModule.TEXT, true);
    }

    @Override
    public boolean mouseClicked(net.minecraft.client.input.MouseButtonEvent ev, boolean doubleClick) {
        double mx = ev.x(), my = ev.y();
        int button = ev.button();
        for (int i = Modules.ALL.size() - 1; i >= 0; i--) {
            HudModule m = Modules.ALL.get(i);
            if (!m.active() || !m.hasHud()) continue;
            if (mx >= m.x && mx < m.x + m.screenW() && my >= m.y && my < m.y + m.screenH()) {
                dragging = m;
                offX = (int) mx - m.x;
                offY = (int) my - m.y;
                return true;
            }
        }
        return super.mouseClicked(ev, doubleClick);
    }

    @Override
    public boolean mouseDragged(net.minecraft.client.input.MouseButtonEvent ev, double dx, double dy) {
        double mx = ev.x(), my = ev.y();
        if (dragging != null) {
            dragging.x = Math.max(0, Math.min(width - dragging.screenW(), (int) mx - offX));
            dragging.y = Math.max(0, Math.min(height - dragging.screenH(), (int) my - offY));
            return true;
        }
        return super.mouseDragged(ev, dx, dy);
    }

    @Override
    public boolean mouseReleased(net.minecraft.client.input.MouseButtonEvent ev) {
        dragging = null;
        return super.mouseReleased(ev);
    }

    @Override
    public void onClose() {
        Config.save();
        minecraft.gui.setScreen(parent);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
