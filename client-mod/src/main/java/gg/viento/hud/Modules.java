package gg.viento.hud;

import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.font.TextRenderer;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.network.PlayerListEntry;
import net.minecraft.entity.EquipmentSlot;
import net.minecraft.entity.effect.StatusEffectInstance;
import net.minecraft.entity.player.PlayerEntity;
import net.minecraft.item.ItemStack;
import net.minecraft.util.math.BlockPos;

/** All built-in modules. Every one is cheap: plain text/item drawing, no extra world scans. */
public final class Modules {
    public static final List<HudModule> ALL = new ArrayList<>();
    public static final Zoom ZOOM = new Zoom();

    static {
        ALL.add(new Fps());
        ALL.add(new Cps());
        ALL.add(new Keystrokes());
        ALL.add(new Coords());
        ALL.add(new Armor());
        ALL.add(new Effects());
        ALL.add(new Speed());
        ALL.add(new Ping());
        ALL.add(new Clock());
        ALL.add(ZOOM);
        ALL.add(new ToggleSprint());
    }

    private Modules() {
    }

    static TextRenderer tr(MinecraftClient mc) {
        return mc.textRenderer;
    }

    // ------------------------------------------------------------------ HUD

    static final class Fps extends HudModule {
        Fps() { super("fps", "hud", true, 4, 4); }
        public String icon() { return "FPS"; }
        public void render(DrawContext ctx, MinecraftClient mc) {
            box(ctx, tr(mc), mc.getCurrentFps() + " FPS");
        }
    }

    static final class Cps extends HudModule {
        Cps() { super("cps", "pvp", false, 4, 20); }
        public String icon() { return "CPS"; }
        public void render(DrawContext ctx, MinecraftClient mc) {
            box(ctx, tr(mc), Clicks.left() + " | " + Clicks.right() + " CPS");
        }
    }

    static final class Coords extends HudModule {
        Coords() { super("coords", "hud", true, 4, 36); }
        public String icon() { return "XYZ"; }
        public void render(DrawContext ctx, MinecraftClient mc) {
            PlayerEntity p = mc.player;
            if (p == null) return;
            BlockPos pos = p.getBlockPos();
            String biome = mc.world == null ? "" : mc.world.getBiome(pos).getKey().map(k -> k.getValue().getPath()).orElse("");
            String dir = p.getHorizontalFacing().asString();
            box(ctx, tr(mc), String.format("%d %d %d  %s  %s", pos.getX(), pos.getY(), pos.getZ(), dir, biome));
        }
    }

    static final class Speed extends HudModule {
        private double lastX;
        private double lastZ;
        private double speed;
        private boolean init;

        Speed() { super("speed", "hud", false, 4, 52); }
        public String icon() { return "m/s"; }

        @Override
        public void tick(MinecraftClient mc) {
            if (mc.player == null) { init = false; return; }
            double px = mc.player.getX();
            double pz = mc.player.getZ();
            if (init) {
                double dx = px - lastX;
                double dz = pz - lastZ;
                // blocks per tick -> blocks per second, lightly smoothed
                speed = speed * 0.6 + Math.sqrt(dx * dx + dz * dz) * 20.0 * 0.4;
            }
            lastX = px;
            lastZ = pz;
            init = true;
        }

        public void render(DrawContext ctx, MinecraftClient mc) {
            box(ctx, tr(mc), String.format("%.2f b/s", speed));
        }
    }

    static final class Ping extends HudModule {
        Ping() { super("ping", "hud", false, 4, 68); }
        public String icon() { return "ms"; }
        public void render(DrawContext ctx, MinecraftClient mc) {
            if (mc.player == null || mc.getNetworkHandler() == null) return;
            PlayerListEntry e = mc.getNetworkHandler().getPlayerListEntry(mc.player.getUuid());
            box(ctx, tr(mc), (e == null ? 0 : e.getLatency()) + " ms");
        }
    }

    static final class Clock extends HudModule {
        private static final DateTimeFormatter F = DateTimeFormatter.ofPattern("HH:mm");
        Clock() { super("clock", "hud", false, 4, 84); }
        public String icon() { return "12:00"; }
        public void render(DrawContext ctx, MinecraftClient mc) {
            box(ctx, tr(mc), LocalTime.now().format(F));
        }
    }

    static final class Armor extends HudModule {
        private static final EquipmentSlot[] SLOTS = {
            EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET, EquipmentSlot.MAINHAND
        };
        Armor() { super("armor", "pvp", true, 4, 120); }
        public String icon() { return "[#]"; }
        public void render(DrawContext ctx, MinecraftClient mc) {
            if (mc.player == null) return;
            TextRenderer t = tr(mc);
            int row = 0;
            int maxW = 0;
            for (EquipmentSlot s : SLOTS) {
                ItemStack st = mc.player.getEquippedStack(s);
                if (st.isEmpty()) continue;
                int yy = y + row * 18;
                ctx.drawItem(st, x, yy);
                String txt = st.isDamageable() ? String.valueOf(st.getMaxDamage() - st.getDamage()) : (st.getCount() > 1 ? "x" + st.getCount() : "");
                int color = TEXT;
                if (st.isDamageable() && st.getMaxDamage() > 0) {
                    float left = 1f - (float) st.getDamage() / st.getMaxDamage();
                    color = left < 0.2f ? 0xFFFF6B6B : left < 0.5f ? 0xFFF5B546 : TEXT;
                }
                ctx.drawText(t, txt, x + 19, yy + 5, color, true);
                maxW = Math.max(maxW, 19 + t.getWidth(txt));
                row++;
            }
            w = Math.max(maxW, 16);
            h = Math.max(row * 18, 16);
        }
    }

    static final class Effects extends HudModule {
        Effects() { super("effects", "hud", true, 4, 220); }
        public String icon() { return "(+)"; }
        public void render(DrawContext ctx, MinecraftClient mc) {
            if (mc.player == null) return;
            TextRenderer t = tr(mc);
            int row = 0;
            int maxW = 0;
            for (StatusEffectInstance e : mc.player.getStatusEffects()) {
                String name = e.getEffectType().value().getName().getString();
                if (e.getAmplifier() > 0) name += " " + (e.getAmplifier() + 1);
                String time;
                if (e.isInfinite()) {
                    time = "**:**";
                } else {
                    int secs = e.getDuration() / 20;
                    time = String.format("%d:%02d", secs / 60, secs % 60);
                }
                String line = name + "  " + time;
                int yy = y + row * 12;
                ctx.drawText(t, line, x, yy, TEXT, true);
                maxW = Math.max(maxW, t.getWidth(line));
                row++;
            }
            w = Math.max(maxW, 40);
            h = Math.max(row * 12, 10);
        }
    }

    static final class Keystrokes extends HudModule {
        Keystrokes() { super("keystrokes", "pvp", false, 4, 300); }
        public String icon() { return "WASD"; }

        private void key(DrawContext ctx, TextRenderer t, String label, int kx, int ky, int kw, boolean down) {
            ctx.fill(kx, ky, kx + kw, ky + 18, down ? 0xC03EC5E8 : BG);
            int tw = t.getWidth(label);
            ctx.drawText(t, label, kx + (kw - tw) / 2, ky + 5, down ? 0xFF04202A : TEXT, !down);
        }

        public void render(DrawContext ctx, MinecraftClient mc) {
            TextRenderer t = tr(mc);
            var o = mc.options;
            key(ctx, t, "W", x + 20, y, 18, o.forwardKey.isPressed());
            key(ctx, t, "A", x, y + 20, 18, o.leftKey.isPressed());
            key(ctx, t, "S", x + 20, y + 20, 18, o.backKey.isPressed());
            key(ctx, t, "D", x + 40, y + 20, 18, o.rightKey.isPressed());
            key(ctx, t, Clicks.left() + " LMB", x, y + 40, 28, o.attackKey.isPressed());
            key(ctx, t, Clicks.right() + " RMB", x + 30, y + 40, 28, o.useKey.isPressed());
            key(ctx, t, "___", x, y + 60, 58, o.jumpKey.isPressed());
            w = 58;
            h = 78;
        }
    }

    // ------------------------------------------------------------------ non-HUD

    /** Hold the zoom key to zoom in (FOV / 4). Applied in GameRendererMixin. */
    public static final class Zoom extends HudModule {
        public boolean active;
        Zoom() { super("zoom", "util", true, 0, 0); }
        public String icon() { return "(o)"; }
        @Override public boolean hasHud() { return false; }
        public void render(DrawContext ctx, MinecraftClient mc) { }
    }

    /** Keeps sprinting while walking forward (same as holding the sprint key). */
    static final class ToggleSprint extends HudModule {
        ToggleSprint() { super("togglesprint", "pvp", false, 0, 0); }
        public String icon() { return ">>"; }
        @Override public boolean hasHud() { return false; }
        @Override
        public void tick(MinecraftClient mc) {
            var p = mc.player;
            if (p == null) return;
            if (mc.options.forwardKey.isPressed() && !p.isSneaking() && !p.isUsingItem()
                    && p.getHungerManager().getFoodLevel() > 6 && !p.horizontalCollision) {
                p.setSprinting(true);
            }
        }
        public void render(DrawContext ctx, MinecraftClient mc) { }
    }
}
