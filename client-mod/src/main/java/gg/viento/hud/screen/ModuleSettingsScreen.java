package gg.viento.hud.screen;

import gg.viento.hud.Config;
import gg.viento.hud.HudModule;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.widget.ButtonWidget;
import net.minecraft.text.Text;

/** Per-module style: color, chroma, background, shadow, brackets, scale. Opened with right-click on a card. */
public class ModuleSettingsScreen extends Screen {
    private final Screen parent;
    private final HudModule m;

    public ModuleSettingsScreen(Screen parent, HudModule m) {
        super(m.name());
        this.parent = parent;
        this.m = m;
    }

    private Text onOff(String key, boolean v) {
        return Text.translatable(key).append(": ").append(Text.translatable(v ? "viento-hud.on" : "viento-hud.off"));
    }

    private Text zoneText() {
        return Text.translatable("viento-hud.set.zone").append(": ")
                .append(m.zone.isEmpty() ? Text.translatable("viento-hud.set.zone.local") : Text.literal(gg.viento.hud.Zones.city(m.zone)));
    }

    @Override
    protected void init() {
        int cx = width / 2 - 100;
        int y = height / 2 - 70;
        addDrawableChild(ButtonWidget.builder(Text.translatable("viento-hud.set.color"), b -> m.color = (m.color + 1) % HudModule.COLORS.length)
                .dimensions(cx, y, 200, 20).build());
        addDrawableChild(ButtonWidget.builder(onOff("viento-hud.set.chroma", m.chroma), b -> {
            m.chroma = !m.chroma;
            b.setMessage(onOff("viento-hud.set.chroma", m.chroma));
        }).dimensions(cx, y + 24, 200, 20).build());
        addDrawableChild(ButtonWidget.builder(onOff("viento-hud.set.background", m.background), b -> {
            m.background = !m.background;
            b.setMessage(onOff("viento-hud.set.background", m.background));
        }).dimensions(cx, y + 48, 200, 20).build());
        addDrawableChild(ButtonWidget.builder(onOff("viento-hud.set.shadow", m.shadow), b -> {
            m.shadow = !m.shadow;
            b.setMessage(onOff("viento-hud.set.shadow", m.shadow));
        }).dimensions(cx, y + 72, 200, 20).build());
        addDrawableChild(ButtonWidget.builder(onOff("viento-hud.set.brackets", m.brackets), b -> {
            m.brackets = !m.brackets;
            b.setMessage(onOff("viento-hud.set.brackets", m.brackets));
        }).dimensions(cx, y + 96, 200, 20).build());
        addDrawableChild(ButtonWidget.builder(Text.literal("-"), b -> m.scale = Math.max(0.5f, Math.round((m.scale - 0.1f) * 10) / 10f))
                .dimensions(cx, y + 120, 40, 20).build());
        addDrawableChild(ButtonWidget.builder(Text.literal("+"), b -> m.scale = Math.min(2.0f, Math.round((m.scale + 0.1f) * 10) / 10f))
                .dimensions(cx + 160, y + 120, 40, 20).build());
        int doneY = y + 150;
        if (m.zone != null) {
            addDrawableChild(ButtonWidget.builder(zoneText(), b -> {
                m.zone = gg.viento.hud.Zones.next(m.zone);
                b.setMessage(zoneText());
            }).dimensions(cx, y + 146, 200, 20).build());
            doneY = y + 172;
        }
        addDrawableChild(ButtonWidget.builder(Text.translatable("viento-hud.set.done"), b -> close())
                .dimensions(cx, doneY, 200, 20).build());
    }

    @Override
    public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        super.render(ctx, mouseX, mouseY, delta);
        int cx = width / 2;
        int y = height / 2 - 70;
        ctx.drawCenteredTextWithShadow(textRenderer, m.name(), cx, y - 30, HudModule.ACCENT);
        // color swatch next to the color button
        ctx.fill(cx + 106, y + 4, cx + 118, y + 16, m.textColor());
        ctx.drawCenteredTextWithShadow(textRenderer, Text.translatable("viento-hud.set.scale").append(": " + Math.round(m.scale * 100) + "%"), cx, y + 126, HudModule.TEXT);
        // live preview
        if (m.hasHud() && client != null && client.player != null) {
            int ox = m.x, oy = m.y;
            m.x = cx - 40;
            m.y = y + (m.zone != null ? 198 : 176);
            m.renderScaled(ctx, client);
            m.x = ox;
            m.y = oy;
        }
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
