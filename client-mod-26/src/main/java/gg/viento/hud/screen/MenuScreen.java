package gg.viento.hud.screen;

import gg.viento.hud.Config;
import gg.viento.hud.HudModule;
import gg.viento.hud.Modules;
import java.util.List;
import java.util.stream.Collectors;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Module menu (Right Shift): a scrollable grid of cards with on/off buttons and category tabs.
 * Normal-only modules are tagged; in Light mode they are locked.
 */
public class MenuScreen extends Screen {
    private static final String[] TABS = {"all", "hud", "pvp", "util"};
    private static final int CARD_W = 118;
    private static final int CARD_H = 74;
    private static final int GAP = 8;
    private static final int TOP = 70;

    private final Screen parent;
    private String tab = "all";
    private int scroll;

    public MenuScreen(Screen parent) {
        super(Component.translatable("viento-hud.menu.title"));
        this.parent = parent;
    }

    private List<HudModule> visible() {
        return Modules.ALL.stream().filter(m -> tab.equals("all") || m.category.equals(tab)).collect(Collectors.toList());
    }

    private int cols() {
        return Math.max(2, Math.min(5, (width - 40 + GAP) / (CARD_W + GAP)));
    }

    private int panelW() {
        return cols() * CARD_W + (cols() - 1) * GAP;
    }

    private int left() {
        return (width - panelW()) / 2;
    }

    private int bottom() {
        return height - 34;
    }

    private int maxScroll() {
        int rows = (visible().size() + cols() - 1) / cols();
        int content = rows * (CARD_H + GAP);
        return Math.max(0, content - (bottom() - TOP));
    }

    private boolean locked(HudModule m) {
        return (m.normalOnly && Modules.lightMode) || m.blockedHere();
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor ctx, int mouseX, int mouseY, float delta) {
        super.extractRenderState(ctx, mouseX, mouseY, delta);
        int left = left();
        int panelW = panelW();
        scroll = Math.max(0, Math.min(scroll, maxScroll()));

        ctx.fill(left - 10, 18, left + panelW + 10, height - 12, 0xE00A0E13);
        ctx.text(font, Component.literal("Viento").withStyle(s -> s.withBold(true)), left, 28, HudModule.ACCENT, false);
        ctx.text(font, Component.translatable("viento-hud.menu.title"), left + 44, 28, HudModule.TEXT, false);
        Component mode = Component.translatable(Modules.lightMode ? "viento-hud.mode.light" : "viento-hud.mode.normal");
        ctx.text(font, mode, left + 44 + font.width(Component.translatable("viento-hud.menu.title")) + 10, 28, HudModule.MUTED, false);

        Component edit = Component.translatable("viento-hud.menu.edit");
        int ew = font.width(edit) + 16;
        int ex = left + panelW - ew;
        boolean eh = mouseX >= ex && mouseX < ex + ew && mouseY >= 24 && mouseY < 40;
        ctx.fill(ex, 24, ex + ew, 40, eh ? 0xFF2A9BB8 : 0xFF3EC5E8);
        ctx.text(font, edit, ex + 8, 28, 0xFF04202A, false);

        int tx = left;
        for (String t : TABS) {
            Component label = Component.translatable("viento-hud.tab." + t);
            int tw = font.width(label) + 18;
            boolean active = t.equals(tab);
            ctx.fill(tx, 46, tx + tw, 62, active ? 0xFF3EC5E8 : 0xFF18202B);
            ctx.text(font, label, tx + 9, 50, active ? 0xFF04202A : HudModule.MUTED, false);
            tx += tw + 6;
        }

        ctx.enableScissor(left - 2, TOP, left + panelW + 2, bottom());
        List<HudModule> list = visible();
        int cols = cols();
        for (int i = 0; i < list.size(); i++) {
            HudModule m = list.get(i);
            int cx = left + (i % cols) * (CARD_W + GAP);
            int cy = TOP + (i / cols) * (CARD_H + GAP) - scroll;
            if (cy + CARD_H < TOP || cy > bottom()) continue;
            boolean lock = locked(m);
            boolean on = m.enabled && !lock;
            boolean hover = !lock && mouseX >= cx && mouseX < cx + CARD_W && mouseY >= cy && mouseY < cy + CARD_H && mouseY < bottom();
            ctx.fill(cx, cy, cx + CARD_W, cy + CARD_H, hover ? 0xFF18202B : 0xFF11171F);
            ctx.text(font, m.name(), cx + 8, cy + 7, on ? HudModule.TEXT : HudModule.MUTED, false);
            String icon = m.icon();
            ctx.text(font, icon, cx + (CARD_W - font.width(icon)) / 2, cy + 26, on ? HudModule.ACCENT : HudModule.MUTED, true);
            if (m.normalOnly) {
                Component tag = Component.translatable("viento-hud.tag.normal");
                ctx.text(font, tag, cx + CARD_W - font.width(tag) - 6, cy + 7, 0xFF7C8CFF, false);
            }
            int by = cy + CARD_H - 22;
            ctx.fill(cx + 8, by, cx + CARD_W - 8, by + 16, lock ? 0xFF161C24 : on ? 0xFF2E7D4F : 0xFF222C38);
            Component st = Component.translatable(m.blockedHere() ? "viento-hud.server_blocked" : lock ? "viento-hud.locked" : on ? "viento-hud.on" : "viento-hud.off");
            ctx.text(font, st, cx + (CARD_W - font.width(st)) / 2, by + 4, on ? 0xFFB9F5CF : HudModule.MUTED, false);
        }
        ctx.disableScissor();

        if (maxScroll() > 0) {
            int trackH = bottom() - TOP;
            int barH = Math.max(20, trackH * trackH / (trackH + maxScroll()));
            int barY = TOP + (trackH - barH) * scroll / maxScroll();
            ctx.fill(left + panelW + 4, barY, left + panelW + 7, barY + barH, 0x803EC5E8);
        }

        ctx.text(font, Component.translatable(Modules.lightMode ? "viento-hud.menu.hint.light" : "viento-hud.menu.hint"), left, height - 26, HudModule.MUTED, false);
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double horizontal, double vertical) {
        scroll = Math.max(0, Math.min(maxScroll(), scroll - (int) (vertical * 24)));
        return true;
    }

    @Override
    public boolean mouseClicked(net.minecraft.client.input.MouseButtonEvent ev, boolean doubleClick) {
        double mx = ev.x(), my = ev.y();
        int button = ev.button();
        int left = left();
        int panelW = panelW();

        Component edit = Component.translatable("viento-hud.menu.edit");
        int ew = font.width(edit) + 16;
        int ex = left + panelW - ew;
        if (mx >= ex && mx < ex + ew && my >= 24 && my < 40) {
            minecraft.gui.setScreen(new EditScreen(this));
            return true;
        }

        int tx = left;
        for (String t : TABS) {
            int tw = font.width(Component.translatable("viento-hud.tab." + t)) + 18;
            if (mx >= tx && mx < tx + tw && my >= 46 && my < 62) {
                tab = t;
                scroll = 0;
                return true;
            }
            tx += tw + 6;
        }

        if (my >= TOP && my < bottom()) {
            List<HudModule> list = visible();
            int cols = cols();
            for (int i = 0; i < list.size(); i++) {
                int cx = left + (i % cols) * (CARD_W + GAP);
                int cy = TOP + (i / cols) * (CARD_H + GAP) - scroll;
                if (mx >= cx && mx < cx + CARD_W && my >= cy && my < cy + CARD_H) {
                    HudModule m = list.get(i);
                    if (button == 1) { // right-click: style settings
                        minecraft.gui.setScreen(new ModuleSettingsScreen(this, m));
                        return true;
                    }
                    if (locked(m)) return true;
                    m.enabled = !m.enabled;
                    Config.save();
                    return true;
                }
            }
        }
        return super.mouseClicked(ev, doubleClick);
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
