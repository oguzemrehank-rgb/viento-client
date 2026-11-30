package gg.viento.hud.screen;

import gg.viento.hud.Config;
import gg.viento.hud.HudModule;
import gg.viento.hud.Modules;
import java.net.URI;
import java.util.List;
import java.util.Locale;
import java.util.stream.Collectors;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.ConfirmLinkScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;

/**
 * Module menu (Right Shift): glass panel, category side bar, search box and module cards
 * with a line icon, the name and an on/off bar. Gear or right-click opens style settings.
 * Look (glass / clear / dark), color tint and size are chosen in the side bar (MenuStyle).
 */
public class MenuScreen extends Screen {
    private static final String DISCORD = "https://discord.gg/wqxzdGCrwm";
    private static final String[] TABS = {"all", "hud", "pvp", "util"};
    private static final int GAP = 5;
    private static final int BAR_W = 3;

    private static final int LINE = 0x33FFFFFF;
    private static final int WHITE = 0xFFFFFFFF;
    private static final int GREY = 0xFFB4B8BE;
    private static final int DIM = 0xFF7D828A;
    private static final int ON = 0xFF2FA35F;
    private static final int ON_HOVER = 0xFF39B96D;
    private static final int OFF = 0xFFB8384E;
    private static final int OFF_HOVER = 0xFFCC4760;
    private static final int LOCK = 0xFF55595F;
    private static final int DISCORD_COLOR = 0xFF5865F2;

    private static final Identifier LOGO = Identifier.fromNamespaceAndPath("viento-hud", "textures/gui/logo.png");
    private static final Identifier ICONS = Identifier.fromNamespaceAndPath("viento-hud", "textures/gui/icons.png");

    private static String lastTab = "all";
    private static String lastQuery = "";

    private final Screen parent;
    private String tab = lastTab;
    private int scroll;
    private boolean draggingBar;
    private double dragOffset;
    private EditBox search;

    public MenuScreen(Screen parent) {
        super(Component.translatable("viento-hud.menu.title"));
        this.parent = parent;
    }

    // ------------------------------------------------------------------ sizes (compact / large)

    private int sideW() {
        return MenuStyle.large ? 100 : 88;
    }

    private int cardMinW() {
        return MenuStyle.large ? 104 : 82;
    }

    private int cardH() {
        return MenuStyle.large ? 82 : 64;
    }

    private int iconSize() {
        return MenuStyle.large ? 24 : 18;
    }

    private int pw() {
        return Math.min(width - 20, MenuStyle.large ? 540 : 440);
    }

    private int ph() {
        return Math.min(height - 20, MenuStyle.large ? 310 : 256);
    }

    private int px() {
        return (width - pw()) / 2;
    }

    private int py() {
        return (height - ph()) / 2;
    }

    private int contentX() {
        return px() + sideW() + 8;
    }

    /** Card area width (leaves room for the scroll bar). */
    private int contentW() {
        return pw() - sideW() - 16 - BAR_W - 4;
    }

    private int gridTop() {
        return py() + 30;
    }

    private int gridBottom() {
        return py() + ph() - 18;
    }

    private int barX() {
        return contentX() + contentW() + 4;
    }

    private int cols() {
        return Math.max(1, (contentW() + GAP) / (cardMinW() + GAP));
    }

    private int cardW() {
        return (contentW() - (cols() - 1) * GAP) / cols();
    }

    private List<HudModule> visible() {
        String q = search == null ? "" : search.getValue().trim().toLowerCase(Locale.ROOT);
        return Modules.ALL.stream()
                .filter(m -> tab.equals("all") || m.category.equals(tab))
                .filter(m -> q.isEmpty()
                        || m.name().getString().toLowerCase(Locale.ROOT).contains(q)
                        || m.id.contains(q))
                .collect(Collectors.toList());
    }

    private int maxScroll() {
        int rows = (visible().size() + cols() - 1) / cols();
        return Math.max(0, rows * (cardH() + GAP) - GAP - (gridBottom() - gridTop()));
    }

    /** Scroll bar thumb: {y, height}. */
    private int[] thumb() {
        int trackH = gridBottom() - gridTop();
        int max = maxScroll();
        int barH = Math.max(18, trackH * trackH / (trackH + max));
        int barY = gridTop() + (max == 0 ? 0 : (trackH - barH) * scroll / max);
        return new int[] {barY, barH};
    }

    private boolean locked(HudModule m) {
        return (m.normalOnly && Modules.lightMode) || m.blockedHere();
    }

    private int tabY(int i) {
        return py() + 38 + i * 18;
    }

    /** Side bar buttons from the bottom: 0 = Edit HUD, 1 = Discord, 2 = color tone. */
    private int sideBtnY(int i) {
        return py() + ph() - 24 - i * 18;
    }

    @Override
    protected void init() {
        search = new EditBox(font, contentX() + 14, py() + 9, contentW() - 18, 12, Component.translatable("viento-hud.search"));
        search.setHint(Component.translatable("viento-hud.search"));
        search.setBordered(false);
        search.setTextColor(WHITE);
        search.setMaxLength(32);
        search.setValue(lastQuery);
        search.setResponder(s -> {
            lastQuery = s;
            scroll = 0;
        });
        addRenderableWidget(search);
        setInitialFocus(search); // type right away to search
    }

    // ------------------------------------------------------------------ drawing

    @Override
    public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta) {
        int px = px(), py = py(), pw = pw(), ph = ph(), sw = sideW();
        scroll = Math.max(0, Math.min(scroll, maxScroll()));

        // panel + side bar
        g.fill(px, py, px + pw, py + ph, MenuStyle.panel());
        g.outline(px, py, pw, ph, LINE);
        g.fill(px + 1, py + 1, px + sw, py + ph - 1, MenuStyle.side());
        g.fill(px + sw, py + 1, px + sw + 1, py + ph - 1, LINE);

        // brand
        g.blit(RenderPipelines.GUI_TEXTURED, LOGO, px + 8, py + 8, 0f, 0f, 16, 16, 64, 64, 64, 64);
        g.text(font, Component.literal("Viento").withStyle(s -> s.withBold(true)), px + 28, py + 8, WHITE, false);
        g.text(font, Component.translatable(Modules.lightMode ? "viento-hud.mode.light.short" : "viento-hud.mode.normal.short"),
                px + 28, py + 18, DIM, false);

        // categories
        for (int i = 0; i < TABS.length; i++) {
            int ty = tabY(i);
            boolean active = TABS[i].equals(tab);
            boolean hover = inside(mouseX, mouseY, px + 5, ty, sw - 10, 16);
            if (active) g.fill(px + 5, ty, px + sw - 5, ty + 16, 0x40FFFFFF);
            else if (hover) g.fill(px + 5, ty, px + sw - 5, ty + 16, 0x1AFFFFFF);
            g.text(font, Component.translatable("viento-hud.tab." + TABS[i]), px + 10, ty + 4, active ? WHITE : GREY, false);
            String count = String.valueOf(countIn(TABS[i]));
            g.text(font, count, px + sw - 10 - font.width(count), ty + 4, DIM, false);
        }

        // side bar buttons (bottom up)
        sideButton(g, 2, tintLabel(), 0x22FFFFFF, WHITE, mouseX, mouseY);
        sideButton(g, 1, Component.translatable("viento-hud.menu.discord"), DISCORD_COLOR, WHITE, mouseX, mouseY);
        sideButton(g, 0, Component.translatable("viento-hud.menu.edit"), 0xE6E8EAED, 0xFF15171A, mouseX, mouseY);

        // search field
        int cx = contentX(), cw = contentW();
        int sx2 = cx + cw + BAR_W + 4;
        g.fill(cx, py + 6, sx2, py + 22, search.isFocused() ? 0x70000000 : 0x50000000);
        g.outline(cx, py + 6, sx2 - cx, 16, search.isFocused() ? 0x80FFFFFF : LINE);
        icon(g, "_search", cx + 4, py + 9, 10, GREY);

        // cards
        List<HudModule> list = visible();
        int cols = cols(), cardW = cardW(), cardH = cardH();
        int top = gridTop(), bottom = gridBottom();
        g.enableScissor(cx - 1, top, cx + cw + 1, bottom);
        for (int i = 0; i < list.size(); i++) {
            int x = cx + (i % cols) * (cardW + GAP);
            int y = top + (i / cols) * (cardH + GAP) - scroll;
            if (y + cardH < top || y > bottom) continue;
            drawCard(g, list.get(i), x, y, cardW, cardH, mouseX, mouseY, mouseY >= top && mouseY < bottom);
        }
        g.disableScissor();

        if (list.isEmpty()) {
            Component none = Component.translatable("viento-hud.search.none");
            g.text(font, none, cx + (cw - font.width(none)) / 2, top + 30, GREY, false);
        }

        // scroll bar (draggable)
        if (maxScroll() > 0) {
            int[] t = thumb();
            int bx = barX();
            g.fill(bx, top, bx + BAR_W, bottom, 0x22FFFFFF);
            boolean th = draggingBar || inside(mouseX, mouseY, bx - 3, t[0], BAR_W + 6, t[1]);
            g.fill(bx, t[0], bx + BAR_W, t[0] + t[1], th ? 0xFFFFFFFF : 0xAAFFFFFF);
        }

        // hint
        Component hint = Component.translatable(Modules.lightMode ? "viento-hud.menu.hint.light" : "viento-hud.menu.hint");
        g.text(font, font.plainSubstrByWidth(hint.getString(), cw), cx, py + ph - 12, DIM, false);

        super.extractRenderState(g, mouseX, mouseY, delta); // search box on top
    }

    private void sideButton(GuiGraphicsExtractor g, int i, Component label, int bg, int fg, int mouseX, int mouseY) {
        int px = px(), sw = sideW(), y = sideBtnY(i);
        boolean h = inside(mouseX, mouseY, px + 5, y, sw - 10, 16);
        g.fill(px + 5, y, px + sw - 5, y + 16, bg);
        if (h) g.fill(px + 5, y, px + sw - 5, y + 16, 0x26FFFFFF);
        String s = font.plainSubstrByWidth(label.getString(), sw - 14);
        g.text(font, s, px + (sw - font.width(s)) / 2, y + 4, fg, false);
    }

    private Component tintLabel() {
        return Component.translatable("viento-hud.tint." + MenuStyle.TINT_KEYS[MenuStyle.tint]);
    }

    private void drawCard(GuiGraphicsExtractor g, HudModule m, int x, int y, int w, int h, int mouseX, int mouseY, boolean inGrid) {
        boolean lock = locked(m);
        boolean on = m.enabled && !lock;
        boolean hover = inGrid && inside(mouseX, mouseY, x, y, w, h);
        g.fill(x, y, x + w, y + h, hover ? MenuStyle.cardHover() : MenuStyle.card());
        g.outline(x, y, w, h, hover ? 0x55FFFFFF : 0x22FFFFFF);

        // centered line icon
        int is = iconSize();
        int slot = Icons.slot(m.id);
        if (slot >= 0) {
            float u = (slot % Icons.COLS) * Icons.CELL;
            float v = (slot / Icons.COLS) * Icons.CELL;
            int tint = lock ? 0xFF6A6E75 : on ? WHITE : 0xFFC9CDD2;
            g.blit(RenderPipelines.GUI_TEXTURED, ICONS, x + (w - is) / 2, y + 7, u, v, is, is, Icons.CELL, Icons.CELL, Icons.TEX_W, Icons.TEX_H, tint);
        }

        // name (wrapped to two lines when long)
        String[] lines = wrap(m.name().getString(), w - 8);
        int ny = y + is + (lines.length > 1 ? 9 : 12);
        for (String line : lines) {
            g.text(font, line, x + (w - font.width(line)) / 2, ny, lock ? DIM : WHITE, false);
            ny += 9;
        }

        // "Normal" tag top-left, gear top-right
        boolean gh = inGrid && inside(mouseX, mouseY, x + w - 13, y + 1, 12, 12);
        icon(g, "_gear", x + w - 12, y + 2, 10, gh ? WHITE : DIM);

        // status bar
        int barH = MenuStyle.large ? 14 : 12;
        int by = y + h - barH - 4;
        boolean bh = inGrid && !lock && inside(mouseX, mouseY, x + 4, by, w - 8, barH);
        int col = lock ? LOCK : on ? (bh ? ON_HOVER : ON) : (bh ? OFF_HOVER : OFF);
        g.fill(x + 4, by, x + w - 4, by + barH, col);
        String key = m.blockedHere() ? "viento-hud.server_blocked" : lock ? "viento-hud.locked" : on ? "viento-hud.on" : "viento-hud.off";
        String st = font.plainSubstrByWidth(Component.translatable(key).getString().toUpperCase(Locale.ROOT), w - 12);
        g.text(font, st, x + (w - font.width(st)) / 2, by + (barH - 8) / 2, WHITE, false);
    }

    private void icon(GuiGraphicsExtractor g, String id, int x, int y, int size, int color) {
        int slot = Icons.slot(id);
        if (slot < 0) return;
        float u = (slot % Icons.COLS) * Icons.CELL;
        float v = (slot / Icons.COLS) * Icons.CELL;
        g.blit(RenderPipelines.GUI_TEXTURED, ICONS, x, y, u, v, size, size, Icons.CELL, Icons.CELL, Icons.TEX_W, Icons.TEX_H, color);
    }

    /** Splits a name into at most two lines that fit maxW (the second line is cut if still too long). */
    private String[] wrap(String s, int maxW) {
        if (font.width(s) <= maxW) return new String[] {s};
        int cut = -1;
        for (int i = s.length() - 1; i > 0; i--) {
            if (s.charAt(i) == ' ' && font.width(s.substring(0, i)) <= maxW) {
                cut = i;
                break;
            }
        }
        if (cut < 0) return new String[] {font.plainSubstrByWidth(s, maxW)};
        return new String[] {s.substring(0, cut), font.plainSubstrByWidth(s.substring(cut + 1), maxW)};
    }

    private int countIn(String t) {
        return (int) Modules.ALL.stream().filter(m -> t.equals("all") || m.category.equals(t)).count();
    }

    private static boolean inside(double mx, double my, int x, int y, int w, int h) {
        return mx >= x && mx < x + w && my >= y && my < y + h;
    }

    // ------------------------------------------------------------------ input

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double horizontal, double vertical) {
        scroll = Math.max(0, Math.min(maxScroll(), scroll - (int) (vertical * 20)));
        return true;
    }

    private void scrollToThumb(double my) {
        int[] t = thumb();
        int trackH = gridBottom() - gridTop() - t[1];
        if (trackH <= 0) return;
        double pos = (my - dragOffset - gridTop()) / trackH;
        scroll = (int) Math.round(Math.max(0, Math.min(1, pos)) * maxScroll());
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent ev, boolean doubleClick) {
        double mx = ev.x(), my = ev.y();
        int button = ev.button();
        int px = px(), sw = sideW();

        // scroll bar: grab the thumb, or click the track to jump
        if (maxScroll() > 0 && inside(mx, my, barX() - 3, gridTop(), BAR_W + 6, gridBottom() - gridTop())) {
            int[] t = thumb();
            dragOffset = (my >= t[0] && my < t[0] + t[1]) ? my - t[0] : t[1] / 2.0;
            draggingBar = true;
            scrollToThumb(my);
            return true;
        }

        for (int i = 0; i < TABS.length; i++) {
            if (inside(mx, my, px + 5, tabY(i), sw - 10, 16)) {
                tab = lastTab = TABS[i];
                scroll = 0;
                return true;
            }
        }
        for (int i = 0; i <= 2; i++) {
            if (!inside(mx, my, px + 5, sideBtnY(i), sw - 10, 16)) continue;
            switch (i) {
                case 0 -> minecraft.gui.setScreen(new EditScreen(this));
                case 1 -> ConfirmLinkScreen.confirmLinkNow(this, URI.create(DISCORD), true);
                default -> MenuStyle.tint = (MenuStyle.tint + 1) % MenuStyle.TINT_KEYS.length;
            }
            Config.save();
            return true;
        }

        int top = gridTop(), bottom = gridBottom();
        if (my >= top && my < bottom) {
            List<HudModule> list = visible();
            int cols = cols(), cardW = cardW(), cardH = cardH(), cx = contentX();
            for (int i = 0; i < list.size(); i++) {
                int x = cx + (i % cols) * (cardW + GAP);
                int y = top + (i / cols) * (cardH + GAP) - scroll;
                if (!inside(mx, my, x, y, cardW, cardH)) continue;
                HudModule m = list.get(i);
                if (button == com.mojang.blaze3d.platform.InputConstants.MOUSE_BUTTON_RIGHT || inside(mx, my, x + cardW - 13, y + 1, 12, 12)) {
                    minecraft.gui.setScreen(new ModuleSettingsScreen(this, m));
                    return true;
                }
                if (locked(m)) return true;
                m.enabled = !m.enabled;
                Config.save();
                return true;
            }
        }
        return super.mouseClicked(ev, doubleClick);
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent ev, double dx, double dy) {
        if (draggingBar) {
            scrollToThumb(ev.y());
            return true;
        }
        return super.mouseDragged(ev, dx, dy);
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent ev) {
        draggingBar = false;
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
