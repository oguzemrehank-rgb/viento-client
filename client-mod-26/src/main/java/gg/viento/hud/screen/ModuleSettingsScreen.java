package gg.viento.hud.screen;

import gg.viento.hud.Config;
import gg.viento.hud.HudModule;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.components.Button;
import net.minecraft.network.chat.Component;

/** Per-module style: color, chroma, background, shadow, brackets, scale. Opened with right-click on a card. */
public class ModuleSettingsScreen extends Screen {
    private final Screen parent;
    private final HudModule m;

    public ModuleSettingsScreen(Screen parent, HudModule m) {
        super(m.name());
        this.parent = parent;
        this.m = m;
    }

    private Component onOff(String key, boolean v) {
        return Component.translatable(key).append(": ").append(Component.translatable(v ? "viento-hud.on" : "viento-hud.off"));
    }

    private Component zoneText() {
        return Component.translatable("viento-hud.set.zone").append(": ")
                .append(m.zone.isEmpty() ? Component.translatable("viento-hud.set.zone.local") : Component.literal(gg.viento.hud.Zones.city(m.zone)));
    }

    @Override
    protected void init() {
        int cx = width / 2 - 100;
        int y = height / 2 - 70;
        addRenderableWidget(Button.builder(Component.translatable("viento-hud.set.color"), b -> m.color = (m.color + 1) % HudModule.COLORS.length)
                .bounds(cx, y, 200, 20).build());
        addRenderableWidget(Button.builder(onOff("viento-hud.set.chroma", m.chroma), b -> {
            m.chroma = !m.chroma;
            b.setMessage(onOff("viento-hud.set.chroma", m.chroma));
        }).bounds(cx, y + 24, 200, 20).build());
        addRenderableWidget(Button.builder(onOff("viento-hud.set.background", m.background), b -> {
            m.background = !m.background;
            b.setMessage(onOff("viento-hud.set.background", m.background));
        }).bounds(cx, y + 48, 200, 20).build());
        addRenderableWidget(Button.builder(onOff("viento-hud.set.shadow", m.shadow), b -> {
            m.shadow = !m.shadow;
            b.setMessage(onOff("viento-hud.set.shadow", m.shadow));
        }).bounds(cx, y + 72, 200, 20).build());
        addRenderableWidget(Button.builder(onOff("viento-hud.set.brackets", m.brackets), b -> {
            m.brackets = !m.brackets;
            b.setMessage(onOff("viento-hud.set.brackets", m.brackets));
        }).bounds(cx, y + 96, 200, 20).build());
        addRenderableWidget(Button.builder(Component.literal("-"), b -> m.scale = Math.max(0.5f, Math.round((m.scale - 0.1f) * 10) / 10f))
                .bounds(cx, y + 120, 40, 20).build());
        addRenderableWidget(Button.builder(Component.literal("+"), b -> m.scale = Math.min(2.0f, Math.round((m.scale + 0.1f) * 10) / 10f))
                .bounds(cx + 160, y + 120, 40, 20).build());
        int doneY = y + 150;
        if (m.zone != null) {
            addRenderableWidget(Button.builder(zoneText(), b -> {
                m.zone = gg.viento.hud.Zones.next(m.zone);
                b.setMessage(zoneText());
            }).bounds(cx, y + 146, 200, 20).build());
            doneY = y + 172;
        }
        addRenderableWidget(Button.builder(Component.translatable("viento-hud.set.done"), b -> onClose())
                .bounds(cx, doneY, 200, 20).build());
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor ctx, int mouseX, int mouseY, float delta) {
        super.extractRenderState(ctx, mouseX, mouseY, delta);
        int cx = width / 2;
        int y = height / 2 - 70;
        ctx.centeredText(font, m.name(), cx, y - 30, HudModule.ACCENT);
        // color swatch next to the color button
        ctx.fill(cx + 106, y + 4, cx + 118, y + 16, m.textColor());
        ctx.centeredText(font, Component.translatable("viento-hud.set.scale").append(": " + Math.round(m.scale * 100) + "%"), cx, y + 126, HudModule.TEXT);
        // live preview
        if (m.hasHud() && minecraft != null && minecraft.player != null) {
            int ox = m.x, oy = m.y;
            m.x = cx - 40;
            m.y = y + (m.zone != null ? 198 : 176);
            m.renderScaled(ctx, minecraft);
            m.x = ox;
            m.y = oy;
        }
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
