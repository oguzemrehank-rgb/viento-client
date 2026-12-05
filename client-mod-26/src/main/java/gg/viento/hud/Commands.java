package gg.viento.hud;

import static net.fabricmc.fabric.api.client.command.v2.ClientCommands.argument;
import static net.fabricmc.fabric.api.client.command.v2.ClientCommands.literal;

import com.mojang.brigadier.arguments.StringArgumentType;
import net.fabricmc.fabric.api.client.command.v2.ClientCommandRegistrationCallback;
import net.fabricmc.fabric.api.client.command.v2.FabricClientCommandSource;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import net.minecraft.ChatFormatting;

/**
 * Client-side chat commands (never sent to the server):
 *   /viento timer 5m | 90s | 1h30m | 2:30 | stop | pause
 *   /viento stopwatch start | pause | reset
 *   /viento shot copy | save | folder | open <file>   (buttons of the F2 message)
 */
final class Commands {
    private Commands() {
    }

    private static int say(FabricClientCommandSource src, Component t) {
        src.sendFeedback(Component.literal("[Viento] ").withStyle(ChatFormatting.AQUA).append(t));
        return 1;
    }

    static void register() {
        ClientCommandRegistrationCallback.EVENT.register((dispatcher, access) -> dispatcher.register(literal("viento")
                .then(literal("timer")
                        .executes(c -> {
                            Timers.timerToggle();
                            return say(c.getSource(), Component.translatable("viento-hud.timer.started", Timers.format(Timers.timerLeftMs())));
                        })
                        .then(literal("stop").executes(c -> {
                            Timers.timerStop();
                            return say(c.getSource(), Component.translatable("viento-hud.timer.stopped"));
                        }))
                        .then(literal("pause").executes(c -> {
                            Timers.timerToggle();
                            return 1;
                        }))
                        .then(argument("time", StringArgumentType.greedyString()).executes(c -> {
                            int sec = Timers.parseDuration(StringArgumentType.getString(c, "time").replace(" ", ""));
                            if (sec <= 0) return say(c.getSource(), Component.translatable("viento-hud.timer.bad").withStyle(ChatFormatting.RED));
                            Timers.timerStart(sec);
                            return say(c.getSource(), Component.translatable("viento-hud.timer.started", Timers.format(sec * 1000L)));
                        })))
                .then(literal("stopwatch")
                        .then(literal("start").executes(c -> {
                            Timers.stopwatchStart();
                            return say(c.getSource(), Component.translatable("viento-hud.stopwatch.msg", "start"));
                        }))
                        .then(literal("pause").executes(c -> {
                            Timers.stopwatchPause();
                            return say(c.getSource(), Component.translatable("viento-hud.stopwatch.msg", "pause"));
                        }))
                        .then(literal("reset").executes(c -> {
                            Timers.stopwatchReset();
                            return say(c.getSource(), Component.translatable("viento-hud.stopwatch.msg", "reset"));
                        })))
                .then(literal("shot")
                        .then(literal("copy").executes(c -> shot(c.getSource(), "copy")))
                        .then(literal("save").executes(c -> shot(c.getSource(), "save")))
                        .then(literal("folder").executes(c -> shot(c.getSource(), "folder")))
                        .then(literal("open").then(argument("name", StringArgumentType.greedyString()).executes(c -> {
                            Shots.open(Minecraft.getInstance(), StringArgumentType.getString(c, "name"));
                            return 1;
                        }))))));
    }

    private static int shot(FabricClientCommandSource src, String action) {
        Component err = Shots.handle(Minecraft.getInstance(), action);
        if (err != null) say(src, err);
        return 1;
    }
}
