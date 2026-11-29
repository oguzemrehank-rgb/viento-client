package gg.viento.hud.screen;

import gg.viento.hud.Config;
import gg.viento.hud.HudModule;
import gg.viento.hud.Modules;
import java.util.List;
import java.util.stream.Collectors;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.text.Text;

/** Module menu (Right Shift): a grid of cards with on/off buttons and category tabs, Viento colors. */
public class MenuScreen extends Screen {
    private static final String[] TABS = {"all", "hud", "pvp", "util"};
    private static final int CARD_W = 118;
    private static final int CARD_H = 74;
    private static final int GAP = 8;
    private static final int COLS = 4;

    private final Screen parent;
    private String tab = "all";

    public MenuScreen(Screen parent) {
        super(Text.translatable("viento-hud.menu.title"));
        this.parent = parent;
    }

    private List<HudModule> visible() {
        return Modules.ALL.stream().filter(m -> tab.equals("all") || m.category.equals(tab)).collect(Collectors.toList());
    }

    private int gridLeft() {
        return (width - (COLS * CARD_W + (COLS - 1) * GAP)) / 2;
    }

    private int gridTop() {
        return 70;
    }

    @Override
    public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        super.render(ctx, mouseX, mouseY, delta);
        int left = gridLeft();
        int panelW = COLS * CARD_W + (COLS - 1) * GAP;

        // header
        ctx.fill(left - 10, 18, left + panelW + 10, height - 12, 0xE00A0E13);
        ctx.drawText(textRenderer, Text.literal("Viento").styled(s -> s.withBold(true)), left, 28, HudModule.ACCENT, false);
        ctx.drawText(textRenderer, Text.translatable("viento-hud.menu.title"), left + 44, 28, HudModule.TEXT, false);

        // edit HUD button (top right)
        Text edit = Text.translatable("viento-hud.menu.edit");
        int ew = textRenderer.getWidth(edit) + 16;
        int ex = left + panelW - ew;
        boolean eh = mouseX >= ex && mouseX < ex + ew && mouseY >= 24 && mouseY < 40;
        ctx.fill(ex, 24, ex + ew, 40, eh ? 0xFF2A9BB8 : 0xFF3EC5E8);
        ctx.drawText(textRenderer, edit, ex + 8, 28, 0xFF04202A, false);

        // tabs
        int tx = left;
        for (String t : TABS) {
            Text label = Text.translatable("viento-hud.tab." + t);
            int tw = textRenderer.getWidth(label) + 18;
            boolean active = t.equals(tab);
            ctx.fill(tx, 46, tx + tw, 62, active ? 0xFF3EC5E8 : 0xFF18202B);
            ctx.drawText(textRenderer, label, tx + 9, 50, active ? 0xFF04202A : HudModule.MUTED, false);
            tx += tw + 6;
        }

        // cards
        List<HudModule> list = visible();
        for (int i = 0; i < list.size(); i++) {
            HudModule m = list.get(i);
            int cx = left + (i % COLS) * (CARD_W + GAP);
            int cy = gridTop() + (i / COLS) * (CARD_H + GAP);
            boolean hover = mouseX >= cx && mouseX < cx + CARD_W && mouseY >= cy && mouseY < cy + CARD_H;
            ctx.fill(cx, cy, cx + CARD_W, cy + CARD_H, hover ? 0xFF18202B : 0xFF11171F);
            ctx.drawText(textRenderer, m.name(), cx + 8, cy + 7, m.enabled ? HudModule.TEXT : HudModule.MUTED, false);
            String icon = m.icon();
            ctx.drawText(textRenderer, icon, cx + (CARD_W - textRenderer.getWidth(icon)) / 2, cy + 26, m.enabled ? HudModule.ACCENT : HudModule.MUTED, true);
            if (m.impact() > 0) {
                ctx.drawText(textRenderer, "!", cx + CARD_W - 10, cy + 7, 0xFFF5B546, false);
            }
            // on/off button
            int by = cy + CARD_H - 22;
            ctx.fill(cx + 8, by, cx + CARD_W - 8, by + 16, m.enabled ? 0xFF2E7D4F : 0xFF222C38);
            Text st = Text.translatable(m.enabled ? "viento-hud.on" : "viento-hud.off");
            ctx.drawText(textRenderer, st, cx + (CARD_W - textRenderer.getWidth(st)) / 2, by + 4, m.enabled ? 0xFFB9F5CF : HudModule.MUTED, false);
        }

        ctx.drawText(textRenderer, Text.translatable("viento-hud.menu.hint"), left, height - 26, HudModule.MUTED, false);
    }

    @Override
    public boolean mouseClicked(double mx, double my, int button) {
        int left = gridLeft();
        int panelW = COLS * CARD_W + (COLS - 1) * GAP;

        Text edit = Text.translatable("viento-hud.menu.edit");
        int ew = textRenderer.getWidth(edit) + 16;
        int ex = left + panelW - ew;
        if (mx >= ex && mx < ex + ew && my >= 24 && my < 40) {
            client.setScreen(new EditScreen(this));
            return true;
        }

        int tx = left;
        for (String t : TABS) {
            int tw = textRenderer.getWidth(Text.translatable("viento-hud.tab." + t)) + 18;
            if (mx >= tx && mx < tx + tw && my >= 46 && my < 62) {
                tab = t;
                return true;
            }
            tx += tw + 6;
        }

        List<HudModule> list = visible();
        for (int i = 0; i < list.size(); i++) {
            int cx = left + (i % COLS) * (CARD_W + GAP);
            int cy = gridTop() + (i / COLS) * (CARD_H + GAP);
            if (mx >= cx && mx < cx + CARD_W && my >= cy && my < cy + CARD_H) {
                HudModule m = list.get(i);
                m.enabled = !m.enabled;
                Config.save();
                return true;
            }
        }
        return super.mouseClicked(mx, my, button);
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
