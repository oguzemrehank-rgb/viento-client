package gg.viento.hud;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.util.Base64;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.texture.NativeImage;
import net.minecraft.client.util.ScreenshotRecorder;
import net.minecraft.text.ClickEvent;
import net.minecraft.text.HoverEvent;
import net.minecraft.text.MutableText;
import net.minecraft.text.Text;
import net.minecraft.util.Formatting;
import net.minecraft.util.Util;

/**
 * Screenshot helpers.
 * 1) PrtScn / Win+Shift+S open the Windows snipping overlay, the game loses focus and vanilla opens the
 *    pause menu, which then ends up in the picture. We watch those keys (Windows only) and skip the
 *    "pause on lost focus" until the game gets focus back.
 * 2) F2: instead of silently saving, the shot is kept in memory and the chat offers [Copy] / [Save].
 */
public final class Shots {
    private static final int VK_SHIFT = 0x10;
    private static final int VK_SNAPSHOT = 0x2C;
    private static final int VK_LWIN = 0x5B;
    private static final int VK_RWIN = 0x5C;
    private static final int VK_S = 0x53;

    private static boolean windows = Util.getOperatingSystem() == Util.OperatingSystem.WINDOWS;
    private static long lastSnipKey;
    private static boolean suppress;

    private static NativeImage pending;
    private static long pendingTime;

    private Shots() {
    }

    private static boolean down(int vk) {
        // high bit = down now, low bit = pressed since the last call
        return (org.lwjgl.system.windows.User32.GetAsyncKeyState(vk) & 0x8001) != 0;
    }

    /** Called every frame from GameRenderer.render (cheap: a few user32 calls). */
    public static void frame(MinecraftClient mc) {
        if (!windows || !Modules.SNIP_FIX.active()) return;
        try {
            boolean snap = down(VK_SNAPSHOT);
            boolean win = down(VK_LWIN) || down(VK_RWIN);
            boolean winShiftS = win && down(VK_SHIFT) && down(VK_S);
            if (snap || winShiftS) lastSnipKey = System.currentTimeMillis();
        } catch (Throwable t) {
            windows = false; // user32 not available
            return;
        }
        if (mc.isWindowFocused()) {
            suppress = false;
        } else if (System.currentTimeMillis() - lastSnipKey < 2000) {
            suppress = true;
        }
    }

    /** True while the snipping overlay has the focus: do not open the pause menu. */
    public static boolean suppressPause() {
        return suppress;
    }

    // ------------------------------------------------------------------ F2

    /** Replaces the vanilla F2 save: keeps the image and asks in chat. */
    public static void captureF2(MinecraftClient mc) {
        NativeImage img = ScreenshotRecorder.takeScreenshot(mc.getFramebuffer());
        if (pending != null) pending.close();
        pending = img;
        pendingTime = System.currentTimeMillis();
        MutableText msg = Text.literal("[Viento] ").formatted(Formatting.AQUA)
                .append(Text.translatable("viento-hud.shot.taken").formatted(Formatting.WHITE))
                .append(" ")
                .append(button("viento-hud.shot.copy", "/viento shot copy", Formatting.GREEN))
                .append(" ")
                .append(button("viento-hud.shot.save", "/viento shot save", Formatting.YELLOW))
                .append(" ")
                .append(button("viento-hud.shot.folder", "/viento shot folder", Formatting.GOLD));
        mc.inGameHud.getChatHud().addMessage(msg);
        mc.inGameHud.getChatHud().addMessage(Text.translatable("viento-hud.shot.tip").formatted(Formatting.GRAY, Formatting.ITALIC));
    }

    private static Text button(String key, String cmd, Formatting color) {
        return Text.literal("[").append(Text.translatable(key)).append("]")
                .styled(s -> s.withColor(color).withBold(true)
                        .withClickEvent(new ClickEvent(ClickEvent.Action.RUN_COMMAND, cmd))
                        .withHoverEvent(new HoverEvent(HoverEvent.Action.SHOW_TEXT, Text.translatable(key + ".hover"))));
    }

    /** action = copy | save | folder (save and show it in Explorer). Returns a chat message for the result. */
    public static Text handle(MinecraftClient mc, String action) {
        if (pending == null) return Text.translatable("viento-hud.shot.none").formatted(Formatting.RED);
        NativeImage img = pending;
        pending = null;
        boolean folder = action.equals("folder");
        boolean save = action.equals("save") || folder;
        boolean copy = action.equals("copy");
        Util.getIoWorkerExecutor().execute(() -> {
            try {
                File dir = new File(mc.runDirectory, "screenshots");
                dir.mkdirs();
                File target;
                if (save) {
                    target = uniqueName(dir);
                } else {
                    File tmp = new File(mc.runDirectory, ".viento-tmp");
                    tmp.mkdirs();
                    target = new File(tmp, "clip.png");
                }
                img.writeTo(target);
                if (copy) copyToClipboard(target);
                if (!save) target.delete();
                if (folder) showInFolder(target);
                File shown = target;
                mc.execute(() -> {
                    MutableText t = Text.literal("[Viento] ").formatted(Formatting.AQUA);
                    if (copy) t.append(Text.translatable("viento-hud.shot.copied").formatted(Formatting.GREEN)).append(" ");
                    if (save) t.append(Text.translatable("viento-hud.shot.saved").formatted(Formatting.WHITE)).append(" ")
                            .append(Text.literal(shown.getName()).styled(s -> s.withUnderline(true)
                                    .withClickEvent(new ClickEvent(ClickEvent.Action.OPEN_FILE, shown.getAbsolutePath()))))
                            .append(" ").append(button("viento-hud.shot.folder", "/viento shot open " + shown.getName(), Formatting.GOLD));
                    mc.inGameHud.getChatHud().addMessage(t);
                });
            } catch (Exception e) {
                VientoHud.LOG.warn("Screenshot failed", e);
                mc.execute(() -> mc.inGameHud.getChatHud().addMessage(
                        Text.translatable("viento-hud.shot.failed", String.valueOf(e.getMessage())).formatted(Formatting.RED)));
            } finally {
                img.close();
            }
        });
        return null;
    }

    /** Opens Explorer with the file selected (other systems: the folder). */
    static void showInFolder(File f) {
        try {
            if (windows) new ProcessBuilder("explorer.exe", "/select,", f.getAbsolutePath()).start();
            else Util.getOperatingSystem().open(f.getParentFile());
        } catch (Exception e) {
            VientoHud.LOG.warn("Could not open folder", e);
        }
    }

    /** "/viento shot open <name>": show an already saved shot. */
    public static void open(MinecraftClient mc, String name) {
        File dir = new File(mc.runDirectory, "screenshots");
        File f = new File(dir, new File(name).getName());
        if (f.exists()) showInFolder(f);
        else Util.getOperatingSystem().open(dir);
    }

    private static File uniqueName(File dir) {
        String base = LocalDateTime.now().format(DateTimeFormatter.ofPattern("yyyy-MM-dd_HH.mm.ss"));
        File f = new File(dir, base + ".png");
        for (int i = 1; f.exists(); i++) f = new File(dir, base + "_" + i + ".png");
        return f;
    }

    /** The game runs AWT headless, so the image goes to the clipboard through PowerShell (Windows only). */
    private static void copyToClipboard(File png) throws Exception {
        if (!windows) throw new IllegalStateException("clipboard copy is Windows only");
        String path = png.getAbsolutePath().replace("'", "''");
        String script = "Add-Type -AssemblyName System.Windows.Forms,System.Drawing;"
                + "$i=[System.Drawing.Image]::FromFile('" + path + "');"
                + "[System.Windows.Forms.Clipboard]::SetImage($i);$i.Dispose()";
        String enc = Base64.getEncoder().encodeToString(script.getBytes(StandardCharsets.UTF_16LE));
        Process p = new ProcessBuilder("powershell.exe", "-NoProfile", "-NonInteractive", "-STA", "-WindowStyle", "Hidden",
                "-EncodedCommand", enc).redirectErrorStream(true).start();
        p.getInputStream().readAllBytes();
        if (p.waitFor() != 0) throw new IllegalStateException("powershell exit " + p.exitValue());
    }

    /** Drops a shot nobody chose for within 5 minutes. */
    public static void tick() {
        if (pending != null && System.currentTimeMillis() - pendingTime > 5 * 60_000) {
            pending.close();
            pending = null;
        }
    }
}
