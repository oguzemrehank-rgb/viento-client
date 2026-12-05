package gg.viento.hud;

import net.minecraft.client.Minecraft;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.network.chat.Component;
import net.minecraft.ChatFormatting;

/** Shared state of the stopwatch and the countdown timer (keys, chat commands and HUD read it). */
public final class Timers {
    // ---- stopwatch
    private static long swStart;     // wall time when (re)started, 0 = not running
    private static long swAccum;     // ms counted before the last pause
    private static boolean swEverStarted;

    // ---- countdown
    /** Last chosen duration in seconds (default 5 minutes). */
    public static int timerSeconds = 300;
    private static long timerEnd;    // wall time when it rings, 0 = not running
    private static long timerPausedLeft; // ms left while paused, 0 = none
    private static long ringUntil;   // "TIME!" flashes until this wall time

    private Timers() {
    }

    // ------------------------------------------------------------------ stopwatch

    public static long stopwatchMs() {
        return swAccum + (swStart == 0 ? 0 : System.currentTimeMillis() - swStart);
    }

    public static boolean stopwatchRunning() {
        return swStart != 0;
    }

    /** Starts automatically the first time the module is shown (old behaviour). */
    public static void autoStartStopwatch() {
        if (!swEverStarted) stopwatchStart();
    }

    public static void stopwatchStart() {
        swEverStarted = true;
        if (swStart == 0) swStart = System.currentTimeMillis();
    }

    public static void stopwatchPause() {
        if (swStart != 0) {
            swAccum += System.currentTimeMillis() - swStart;
            swStart = 0;
        }
    }

    public static void stopwatchToggle() {
        if (stopwatchRunning()) stopwatchPause();
        else stopwatchStart();
    }

    public static void stopwatchReset() {
        swEverStarted = true;
        swAccum = 0;
        swStart = stopwatchRunning() ? System.currentTimeMillis() : 0;
    }

    // ------------------------------------------------------------------ countdown

    public static void timerStart(int seconds) {
        timerSeconds = Math.max(1, Math.min(24 * 3600, seconds));
        timerEnd = System.currentTimeMillis() + timerSeconds * 1000L;
        timerPausedLeft = 0;
        ringUntil = 0;
    }

    public static void timerToggle() {
        if (timerEnd != 0) {
            timerPausedLeft = Math.max(1, timerEnd - System.currentTimeMillis());
            timerEnd = 0;
        } else if (timerPausedLeft > 0) {
            timerEnd = System.currentTimeMillis() + timerPausedLeft;
            timerPausedLeft = 0;
        } else {
            timerStart(timerSeconds);
        }
    }

    public static void timerStop() {
        timerEnd = 0;
        timerPausedLeft = 0;
        ringUntil = 0;
    }

    /** Remaining ms (paused value while paused, full duration while idle). */
    public static long timerLeftMs() {
        if (timerEnd != 0) return Math.max(0, timerEnd - System.currentTimeMillis());
        if (timerPausedLeft > 0) return timerPausedLeft;
        return timerSeconds * 1000L;
    }

    public static boolean timerRunning() {
        return timerEnd != 0;
    }

    public static boolean timerPaused() {
        return timerEnd == 0 && timerPausedLeft > 0;
    }

    public static boolean ringing() {
        return System.currentTimeMillis() < ringUntil;
    }

    /** Called every client tick: rings when the countdown reaches zero. */
    public static void tick(Minecraft mc) {
        if (timerEnd != 0 && System.currentTimeMillis() >= timerEnd) {
            timerEnd = 0;
            ringUntil = System.currentTimeMillis() + 6000;
            if (mc.player != null) {
                mc.player.playSound(SoundEvents.NOTE_BLOCK_BELL.value(), 1f, 1f);
                mc.gui.hud.getChat().addClientSystemMessage(Component.literal("[Viento] ").withStyle(ChatFormatting.AQUA)
                        .append(Component.translatable("viento-hud.timer.done", format(timerSeconds * 1000L)).withStyle(ChatFormatting.WHITE)));
            }
        }
        if (ringing() && mc.player != null && (ringUntil - System.currentTimeMillis()) % 1000 < 50) {
            mc.player.playSound(SoundEvents.NOTE_BLOCK_BELL.value(), 0.6f, 1.4f);
        }
    }

    public static String format(long ms) {
        long s = (ms + 999) / 1000;
        if (s >= 3600) return String.format("%d:%02d:%02d", s / 3600, (s / 60) % 60, s % 60);
        return String.format("%02d:%02d", s / 60, s % 60);
    }

    /** Parses "5" (minutes), "90s", "5m", "1h30m", "2:30" into seconds ("d" = dakika = minutes); -1 when invalid. */
    public static int parseDuration(String in) {
        String s = in.trim().toLowerCase(java.util.Locale.ROOT);
        try {
            if (s.contains(":")) {
                String[] p = s.split(":");
                int total = 0;
                for (String part : p) total = total * 60 + Integer.parseInt(part);
                return total > 0 ? total : -1;
            }
            int total = 0;
            int num = -1;
            for (char c : s.toCharArray()) {
                if (Character.isDigit(c)) {
                    num = (num < 0 ? 0 : num * 10) + (c - '0');
                } else if (num >= 0 && (c == 'h' || c == 's' || c == 'm' || c == 'd')) {
                    total += num * (c == 'h' ? 3600 : c == 'm' || c == 'd' ? 60 : 1);
                    num = -1;
                } else {
                    return -1;
                }
            }
            if (num >= 0) total += num * 60; // bare number = minutes
            return total > 0 ? total : -1;
        } catch (NumberFormatException e) {
            return -1;
        }
    }
}
