package gg.viento.hud;

import java.util.ArrayList;
import java.util.List;
import java.util.stream.Collectors;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.core.BlockPos;
import net.minecraft.world.phys.AABB;
import net.minecraft.util.Mth;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.level.LightLayer;

/**
 * All built-in modules. Every one is cheap (plain text/item drawing, no world scans).
 * Light mode keeps the gameplay essentials; modules marked normal() are extra
 * statistics/visual panels that are only available in Normal mode.
 */
public final class Modules {
    /** Set from the launcher (config/viento-hud-launcher.json). */
    public static boolean lightMode;

    /** Servers whose rules forbid some modules (Hypixel: no reach display, no auto-sprint). */
    private static final String[] STRICT_SERVERS = {"hypixel.net", "hypixel.io"};
    public static boolean onStrictServer;

    /** Called every tick. */
    public static void updateServer(Minecraft mc) {
        ServerData s = mc.getCurrentServer();
        boolean strict = false;
        if (s != null && s.ip != null) {
            String a = s.ip.toLowerCase(java.util.Locale.ROOT);
            for (String host : STRICT_SERVERS) {
                if (a.equals(host) || a.endsWith("." + host) || a.startsWith(host + ":") || a.contains("." + host + ":")) strict = true;
            }
        }
        onStrictServer = strict;
    }

    public static final List<HudModule> ALL = new ArrayList<>();
    /** PrtScn / Win+Shift+S: no pause menu while the snipping overlay has focus. */
    public static final Toggle SNIP_FIX = on(new Toggle("snipfix", "util", "PrtSc"));
    /** F2: ask in chat (copy to clipboard / save) instead of saving silently. */
    public static final Toggle F2_SHOT = on(new Toggle("f2shot", "util", "F2"));

    public static final Zoom ZOOM = new Zoom();
    public static final Fullbright FULLBRIGHT = new Fullbright();
    public static final Toggle HIDE_BOSSBAR = new Toggle("hidebossbar", "util", "[-]");
    public static final Toggle HIDE_SCOREBOARD = new Toggle("hidescoreboard", "util", "[=]");
    public static final Toggle CROSSHAIR = (Toggle) new Toggle("crosshair", "pvp", "+").normal();
    public static final Toggle CHAT_TIME = (Toggle) new Toggle("chattime", "util", "12:00").normal();
    public static final Combo COMBO = new Combo();
    public static final Reach REACH = new Reach();
    public static final ToggleSneak TOGGLE_SNEAK = new ToggleSneak();
    public static final Toggle NO_HURTCAM = new Toggle("nohurtcam", "util", "~");

    static {
        // ---- Light + Normal
        ALL.add(new Fps());
        ALL.add(new Cps());
        ALL.add(new Coords());
        ALL.add(new Direction());
        ALL.add(new Armor());
        ALL.add(new Effects());
        ALL.add(new Ping());
        ALL.add(new Memory());
        ALL.add(new ServerAddress());
        ALL.add(ZOOM);
        ALL.add(new ToggleSprint().restricted());
        ALL.add(FULLBRIGHT);
        ALL.add(HIDE_BOSSBAR);
        ALL.add(HIDE_SCOREBOARD);
        // ---- Normal only
        ALL.add(new Keystrokes().normal());
        ALL.add(COMBO.normal());
        ALL.add(REACH.normal().restricted());
        ALL.add(new Speed().normal());
        ALL.add(new Clock("clock", 120, 52, ""));
        ALL.add(new Clock("clock2", 120, 36, "Europe/Amsterdam"));
        ALL.add(new DayCounter().normal());
        ALL.add(new ItemCounter().normal());
        ALL.add(new LightLevel().normal());
        ALL.add(new Saturation().normal());
        ALL.add(new SessionTime().normal());
        ALL.add(new PackDisplay().normal());
        ALL.add(CROSSHAIR);
        ALL.add(CHAT_TIME);
        // ---- HUD 0.2
        ALL.add(new Health());
        ALL.add(new Biome());
        ALL.add(new Cooldowns());
        ALL.add(TOGGLE_SNEAK);
        ALL.add(NO_HURTCAM);
        ALL.add(new Stopwatch().normal());
        ALL.add(new CountdownTimer());
        ALL.add(SNIP_FIX);
        ALL.add(F2_SHOT);
        ALL.add(new TntTimer().normal());
        ALL.add(new YawPitch().normal());
        ALL.add(new EntityCount().normal());
    }

    private static Toggle on(Toggle t) {
        t.enabled = true;
        return t;
    }

    private Modules() {
    }

    static Font tr(Minecraft mc) {
        return mc.font;
    }

    // ------------------------------------------------------------------ HUD (light)

    static final class Fps extends HudModule {
        Fps() { super("fps", "hud", true, 4, 4); }
        public String icon() { return "FPS"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            box(ctx, tr(mc), mc.getFps() + " FPS");
        }
    }

    static final class Cps extends HudModule {
        Cps() { super("cps", "pvp", false, 4, 20); }
        public String icon() { return "CPS"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            box(ctx, tr(mc), Clicks.left() + " | " + Clicks.right() + " CPS");
        }
    }

    static final class Coords extends HudModule {
        Coords() { super("coords", "hud", true, 4, 36); }
        public String icon() { return "XYZ"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            Player p = mc.player;
            if (p == null) return;
            BlockPos pos = p.blockPosition();
            String biome = mc.level == null ? "" : mc.level.getBiome(pos).unwrapKey().map(k -> k.identifier().getPath()).orElse("");
            box(ctx, tr(mc), String.format("%d %d %d  %s", pos.getX(), pos.getY(), pos.getZ(), biome));
        }
    }

    static final class Direction extends HudModule {
        private static final String[] NAMES = {"S", "SW", "W", "NW", "N", "NE", "E", "SE"};
        Direction() { super("direction", "hud", false, 4, 52); }
        public String icon() { return "N"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null) return;
            float yaw = Mth.wrapDegrees(mc.player.getYRot());
            int idx = Math.floorMod(Math.round(yaw / 45f), 8);
            box(ctx, tr(mc), NAMES[idx] + "  " + Math.round(yaw) + "°");
        }
    }

    static final class Ping extends HudModule {
        Ping() { super("ping", "hud", false, 4, 68); }
        public String icon() { return "ms"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null || mc.getConnection() == null) return;
            PlayerInfo e = mc.getConnection().getPlayerInfo(mc.player.getUUID());
            box(ctx, tr(mc), (e == null ? 0 : e.getLatency()) + " ms");
        }
    }

    static final class Memory extends HudModule {
        Memory() { super("memory", "hud", false, 4, 84); }
        public String icon() { return "RAM"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            Runtime rt = Runtime.getRuntime();
            long used = (rt.totalMemory() - rt.freeMemory()) / 1048576L;
            long max = rt.maxMemory() / 1048576L;
            box(ctx, tr(mc), String.format("RAM %d%% (%d/%d MB)", used * 100 / Math.max(1, max), used, max));
        }
    }

    static final class ServerAddress extends HudModule {
        ServerAddress() { super("server", "hud", false, 4, 100); }
        public String icon() { return "IP"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            ServerData s = mc.getCurrentServer();
            box(ctx, tr(mc), s == null ? "Singleplayer" : s.ip);
        }
    }

    static final class Armor extends HudModule {
        private static final EquipmentSlot[] SLOTS = {
            EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET, EquipmentSlot.MAINHAND
        };
        Armor() { super("armor", "pvp", true, 4, 120); }
        public String icon() { return "[#]"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null) return;
            Font t = tr(mc);
            int row = 0;
            int maxW = 0;
            for (EquipmentSlot s : SLOTS) {
                ItemStack st = mc.player.getItemBySlot(s);
                if (st.isEmpty()) continue;
                int yy = y + row * 18;
                ctx.item(st, x, yy);
                String txt = st.isDamageableItem() ? String.valueOf(st.getMaxDamage() - st.getDamageValue()) : (st.getCount() > 1 ? "x" + st.getCount() : "");
                int color = TEXT;
                if (st.isDamageableItem() && st.getMaxDamage() > 0) {
                    float left = 1f - (float) st.getDamageValue() / st.getMaxDamage();
                    color = left < 0.2f ? 0xFFFF6B6B : left < 0.5f ? 0xFFF5B546 : TEXT;
                }
                ctx.text(t, txt, x + 19, yy + 5, color, true);
                maxW = Math.max(maxW, 19 + t.width(txt));
                row++;
            }
            w = Math.max(maxW, 16);
            h = Math.max(row * 18, 16);
        }
    }

    static final class Effects extends HudModule {
        Effects() { super("effects", "hud", true, 4, 220); }
        public String icon() { return "(+)"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null) return;
            Font t = tr(mc);
            int row = 0;
            int maxW = 0;
            for (MobEffectInstance e : mc.player.getActiveEffects()) {
                String name = e.getEffect().value().getDisplayName().getString();
                if (e.getAmplifier() > 0) name += " " + (e.getAmplifier() + 1);
                String time;
                if (e.isInfiniteDuration()) {
                    time = "**:**";
                } else {
                    int secs = e.getDuration() / 20;
                    time = String.format("%d:%02d", secs / 60, secs % 60);
                }
                String line = name + "  " + time;
                ctx.text(t, line, x, y + row * 12, TEXT, true);
                maxW = Math.max(maxW, t.width(line));
                row++;
            }
            w = Math.max(maxW, 40);
            h = Math.max(row * 12, 10);
        }
    }

    // ------------------------------------------------------------------ HUD (normal only)

    static final class Keystrokes extends HudModule {
        Keystrokes() { super("keystrokes", "pvp", false, 4, 300); }
        public String icon() { return "WASD"; }

        private void key(GuiGraphicsExtractor ctx, Font t, String label, int kx, int ky, int kw, boolean down) {
            ctx.fill(kx, ky, kx + kw, ky + 18, down ? 0xC03EC5E8 : BG);
            int tw = t.width(label);
            ctx.text(t, label, kx + (kw - tw) / 2, ky + 5, down ? 0xFF04202A : TEXT, !down);
        }

        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            Font t = tr(mc);
            var o = mc.options;
            key(ctx, t, "W", x + 20, y, 18, o.keyUp.isDown());
            key(ctx, t, "A", x, y + 20, 18, o.keyLeft.isDown());
            key(ctx, t, "S", x + 20, y + 20, 18, o.keyDown.isDown());
            key(ctx, t, "D", x + 40, y + 20, 18, o.keyRight.isDown());
            key(ctx, t, Clicks.left() + " LMB", x, y + 40, 28, o.keyAttack.isDown());
            key(ctx, t, Clicks.right() + " RMB", x + 30, y + 40, 28, o.keyUse.isDown());
            key(ctx, t, "___", x, y + 60, 58, o.keyJump.isDown());
            w = 58;
            h = 78;
        }
    }

    /** Hits in a row without taking damage (fed by the attack callback in VientoHud). */
    public static final class Combo extends HudModule {
        private int combo;
        private long lastHit;
        private int lastHurt;
        Combo() { super("combo", "pvp", false, 120, 4); }
        public String icon() { return "x3"; }
        public void onHit() {
            combo++;
            lastHit = System.currentTimeMillis();
        }
        @Override
        public void tick(Minecraft mc) {
            if (mc.player == null) return;
            int hurt = mc.player.hurtTime;
            if (hurt > lastHurt) combo = 0; // got hit
            lastHurt = hurt;
            if (System.currentTimeMillis() - lastHit > 3000) combo = 0;
        }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            box(ctx, tr(mc), "Combo: " + combo);
        }
    }

    /** Distance to the entity you last hit (eye to hitbox). */
    public static final class Reach extends HudModule {
        private double last = -1;
        private long at;
        Reach() { super("reach", "pvp", false, 120, 20); }
        public String icon() { return "3.0m"; }
        public void onHit(Player p, Entity target) {
            Vec3 eye = p.getEyePosition();
            AABB b = target.getBoundingBox();
            double dx = Math.max(Math.max(b.minX - eye.x, 0), eye.x - b.maxX);
            double dy = Math.max(Math.max(b.minY - eye.y, 0), eye.y - b.maxY);
            double dz = Math.max(Math.max(b.minZ - eye.z, 0), eye.z - b.maxZ);
            last = Math.sqrt(dx * dx + dy * dy + dz * dz);
            at = System.currentTimeMillis();
        }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            boolean fresh = last >= 0 && System.currentTimeMillis() - at < 3000;
            box(ctx, tr(mc), fresh ? String.format("%.2f m", last) : "-- m");
        }
    }

    static final class Speed extends HudModule {
        private double lastX;
        private double lastZ;
        private double speed;
        private boolean init;

        Speed() { super("speed", "hud", false, 120, 36); }
        public String icon() { return "m/s"; }

        @Override
        public void tick(Minecraft mc) {
            if (mc.player == null) { init = false; return; }
            double px = mc.player.getX();
            double pz = mc.player.getZ();
            if (init) {
                double dx = px - lastX;
                double dz = pz - lastZ;
                speed = speed * 0.6 + Math.sqrt(dx * dx + dz * dz) * 20.0 * 0.4;
            }
            lastX = px;
            lastZ = pz;
            init = true;
        }

        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            box(ctx, tr(mc), String.format("%.2f b/s", speed));
        }
    }

    /** Real-time clock; zone "" = this PC, otherwise e.g. Europe/Amsterdam (right-click in the menu to change). */
    static final class Clock extends HudModule {
        Clock(String id, int x, int y, String zone) {
            super(id, "hud", false, x, y);
            this.zone = zone;
        }
        public String icon() { return "12:00"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            box(ctx, tr(mc), Zones.now(zone));
        }
    }

    static final class DayCounter extends HudModule {
        DayCounter() { super("day", "hud", false, 120, 68); }
        public String icon() { return "D7"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.level == null) return;
            long t = mc.level.getDefaultClockTime();
            long tod = (t + 6000) % 24000;
            box(ctx, tr(mc), String.format("Day %d  %02d:%02d", t / 24000 + 1, tod / 1000, (tod % 1000) * 60 / 1000));
        }
    }

    static final class ItemCounter extends HudModule {
        ItemCounter() { super("items", "pvp", false, 120, 84); }
        public String icon() { return "x64"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null) return;
            var inv = mc.player.getInventory();
            ItemStack[] shown = {
                new ItemStack(Items.ARROW), new ItemStack(Items.TOTEM_OF_UNDYING),
                new ItemStack(Items.GOLDEN_APPLE), new ItemStack(Items.ENDER_PEARL)
            };
            int col = 0;
            for (ItemStack s : shown) {
                int n = inv.countItem(s.getItem());
                if (n == 0) continue;
                int xx = x + col * 34;
                ctx.item(s, xx, y);
                ctx.text(tr(mc), String.valueOf(n), xx + 17, y + 5, TEXT, true);
                col++;
            }
            w = Math.max(col * 34, 16);
            h = 16;
        }
    }

    static final class LightLevel extends HudModule {
        LightLevel() { super("light", "hud", false, 120, 104); }
        public String icon() { return "*"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null || mc.level == null) return;
            BlockPos pos = mc.player.blockPosition();
            int block = mc.level.getBrightness(LightLayer.BLOCK, pos);
            int sky = mc.level.getBrightness(LightLayer.SKY, pos);
            box(ctx, tr(mc), "Light " + block + " / sky " + sky);
        }
    }

    static final class Saturation extends HudModule {
        Saturation() { super("saturation", "hud", false, 120, 120); }
        public String icon() { return "%"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null) return;
            var h = mc.player.getFoodData();
            box(ctx, tr(mc), String.format("Food %d  Sat %.1f", h.getFoodLevel(), h.getSaturationLevel()));
        }
    }

    static final class SessionTime extends HudModule {
        private long start;
        SessionTime() { super("session", "hud", false, 120, 136); }
        public String icon() { return "0:42"; }
        @Override
        public void tick(Minecraft mc) {
            if (mc.level == null) start = 0;
            else if (start == 0) start = System.currentTimeMillis();
        }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            long s = start == 0 ? 0 : (System.currentTimeMillis() - start) / 1000;
            box(ctx, tr(mc), String.format("%d:%02d:%02d", s / 3600, (s / 60) % 60, s % 60));
        }
    }

    static final class PackDisplay extends HudModule {
        PackDisplay() { super("packs", "hud", false, 120, 152); }
        public String icon() { return "PACK"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            String names = mc.getResourcePackRepository().getSelectedPacks().stream()
                    .filter(p -> !p.getId().equals("vanilla") && !p.getId().startsWith("fabric"))
                    .map(p -> p.getTitle().getString())
                    .collect(Collectors.joining(", "));
            box(ctx, tr(mc), names.isEmpty() ? "Default pack" : names);
        }
    }

    // ------------------------------------------------------------------ HUD 0.2

    static final class Stopwatch extends HudModule {
        Stopwatch() { super("stopwatch", "hud", false, 220, 4); }
        public String icon() { return "00:00"; }
        @Override
        public void tick(Minecraft mc) {
            Timers.autoStartStopwatch();
        }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            long ms = Timers.stopwatchMs();
            String t = ms >= 3600_000
                    ? String.format("%d:%02d:%02d.%d", ms / 3600_000, (ms / 60000) % 60, (ms / 1000) % 60, (ms / 100) % 10)
                    : String.format("%02d:%02d.%d", ms / 60000, (ms / 1000) % 60, (ms / 100) % 10);
            box(ctx, tr(mc), Timers.stopwatchRunning() ? t : t + " ||");
        }
    }

    /** Countdown: /viento timer 5m (or the timer key), rings with a bell when it reaches zero. */
    static final class CountdownTimer extends HudModule {
        CountdownTimer() { super("timer", "hud", false, 220, 52); }
        public String icon() { return "5:00"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (Timers.ringing()) {
                boolean on = (System.currentTimeMillis() / 400) % 2 == 0;
                int c = color;
                if (on) color = 5;
                box(ctx, tr(mc), "Timer 00:00 !");
                color = c;
                return;
            }
            String t = Timers.format(Timers.timerLeftMs());
            if (Timers.timerPaused()) t += " ||";
            else if (!Timers.timerRunning()) t += " -";
            box(ctx, tr(mc), "Timer " + t);
        }
    }

    static final class TntTimer extends HudModule {
        private int fuse = -1;
        TntTimer() { super("tnt", "pvp", false, 220, 20); }
        public String icon() { return "TNT"; }
        @Override
        public void tick(Minecraft mc) {
            fuse = -1;
            if (mc.level == null || mc.player == null) return;
            for (var e : mc.level.getEntitiesOfClass(net.minecraft.world.entity.item.PrimedTnt.class, mc.player.getBoundingBox().inflate(16), t -> true)) {
                if (fuse < 0 || e.getFuse() < fuse) fuse = e.getFuse();
            }
        }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            box(ctx, tr(mc), fuse < 0 ? "TNT --" : String.format("TNT %.1fs", fuse / 20f));
        }
    }

    static final class Health extends HudModule {
        Health() { super("health", "pvp", false, 220, 36); }
        public String icon() { return "20"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null) return;
            float hp = mc.player.getHealth() + mc.player.getAbsorptionAmount();
            box(ctx, tr(mc), String.format("HP %.1f / %.0f", hp, mc.player.getMaxHealth()));
        }
    }

    static final class YawPitch extends HudModule {
        YawPitch() { super("yawpitch", "hud", false, 220, 52); }
        public String icon() { return "Y/P"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null) return;
            box(ctx, tr(mc), String.format("Yaw %.1f  Pitch %.1f", Mth.wrapDegrees(mc.player.getYRot()), mc.player.getXRot()));
        }
    }

    static final class EntityCount extends HudModule {
        EntityCount() { super("entities", "hud", false, 220, 68); }
        public String icon() { return "E:12"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.level == null) return;
            box(ctx, tr(mc), "Entities " + mc.level.getEntityCount());
        }
    }

    static final class Biome extends HudModule {
        Biome() { super("biome", "hud", false, 220, 84); }
        public String icon() { return "~"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null || mc.level == null) return;
            String b = mc.level.getBiome(mc.player.blockPosition()).unwrapKey().map(k -> k.identifier().getPath()).orElse("?");
            box(ctx, tr(mc), b.replace('_', ' '));
        }
    }

    /** Remaining cooldown of items in the hotbar (ender pearl, chorus fruit, shield...). */
    static final class Cooldowns extends HudModule {
        Cooldowns() { super("cooldowns", "pvp", false, 220, 100); }
        public String icon() { return "CD"; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) {
            if (mc.player == null) return;
            var cd = mc.player.getCooldowns();
            var inv = mc.player.getInventory();
            int row = 0;
            int maxW = 0;
            java.util.Set<net.minecraft.world.item.Item> seen = new java.util.HashSet<>();
            for (int i = 0; i < 9; i++) {
                ItemStack st = inv.getItem(i);
                if (st.isEmpty() || !seen.add(st.getItem())) continue;
                float p = cd.getCooldownPercent(st, 0f);
                if (p <= 0f) continue;
                ctx.item(st, x, y + row * 18);
                String t = Math.round(p * 100) + "%";
                ctx.text(tr(mc), t, x + 19, y + row * 18 + 5, textColor(), shadow);
                maxW = Math.max(maxW, 19 + tr(mc).width(t));
                row++;
            }
            w = Math.max(maxW, 16);
            h = Math.max(row * 18, 16);
        }
    }

    /** Uses the game's own "Sneak: Toggle" option, restored when turned off. */
    static final class ToggleSneak extends HudModule {
        private Boolean saved;
        ToggleSneak() { super("togglesneak", "util", false, 0, 0); }
        public String icon() { return "v"; }
        @Override public boolean hasHud() { return false; }
        public void sync(Minecraft mc) {
            var opt = mc.options.toggleCrouch();
            if (active()) {
                if (saved == null) saved = opt.get();
                if (!opt.get()) opt.set(true);
            } else if (saved != null) {
                opt.set(saved);
                saved = null;
            }
        }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) { }
    }

    // ------------------------------------------------------------------ non-HUD

    /** Simple on/off feature used by a mixin (hide boss bar / scoreboard, crosshair, chat time). */
    public static final class Toggle extends HudModule {
        private final String icon;
        Toggle(String id, String cat, String icon) {
            super(id, cat, false, 0, 0);
            this.icon = icon;
        }
        public String icon() { return icon; }
        @Override public boolean hasHud() { return false; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) { }
    }

    /** Hold the zoom key to zoom in (FOV / 4). Applied in GameRendererMixin. */
    public static final class Zoom extends HudModule {
        public boolean held;
        Zoom() { super("zoom", "util", true, 0, 0); }
        public String icon() { return "(o)"; }
        @Override public boolean hasHud() { return false; }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) { }
    }

    /** Keeps sprinting while walking forward (same as holding the sprint key). */
    static final class ToggleSprint extends HudModule {
        ToggleSprint() { super("togglesprint", "pvp", false, 0, 0); }
        public String icon() { return ">>"; }
        @Override public boolean hasHud() { return false; }
        @Override
        public void tick(Minecraft mc) {
            var p = mc.player;
            if (p == null) return;
            if (mc.options.keyUp.isDown() && !p.isShiftKeyDown() && !p.isUsingItem()
                    && p.getFoodData().getFoodLevel() > 6 && !p.horizontalCollision) {
                p.setSprinting(true);
            }
        }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) { }
    }

    /** Maximum brightness via the gamma option (restored when turned off). */
    public static final class Fullbright extends HudModule {
        private Double saved;
        Fullbright() { super("fullbright", "util", false, 0, 0); }
        public String icon() { return "(*)"; }
        @Override public boolean hasHud() { return false; }

        /** Called every tick, also while disabled, so the old value comes back. */
        public void sync(Minecraft mc) {
            var gamma = mc.options.gamma();
            boolean on = active();
            if (on) {
                if (saved == null) saved = gamma.get();
                if (gamma.get() < 15.0) ((gg.viento.hud.mixin.SimpleOptionAccessor) (Object) gamma).viento$setValue(15.0);
            } else if (saved != null) {
                ((gg.viento.hud.mixin.SimpleOptionAccessor) (Object) gamma).viento$setValue(saved);
                saved = null;
            }
        }
        public void render(GuiGraphicsExtractor ctx, Minecraft mc) { }
    }
}
