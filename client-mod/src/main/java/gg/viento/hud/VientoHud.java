package gg.viento.hud;

import gg.viento.hud.screen.EditScreen;
import gg.viento.hud.screen.MenuScreen;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.HudRenderCallback;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.client.util.InputUtil;
import net.minecraft.util.ActionResult;
import org.lwjgl.glfw.GLFW;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class VientoHud implements ClientModInitializer {
    public static final Logger LOG = LoggerFactory.getLogger("viento-hud");

    private static KeyBinding menuKey;
    private static KeyBinding zoomKey;
    private static KeyBinding stopwatchKey;
    private static KeyBinding stopwatchResetKey;
    private static KeyBinding timerKey;

    @Override
    public void onInitializeClient() {
        Config.loadLauncherMode();
        Config.load();

        menuKey = KeyBindingHelper.registerKeyBinding(
                new KeyBinding("key.viento-hud.menu", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_RIGHT_SHIFT, "category.viento-hud"));
        zoomKey = KeyBindingHelper.registerKeyBinding(
                new KeyBinding("key.viento-hud.zoom", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_C, "category.viento-hud"));

        stopwatchKey = KeyBindingHelper.registerKeyBinding(
                new KeyBinding("key.viento-hud.stopwatch", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_UNKNOWN, "category.viento-hud"));
        stopwatchResetKey = KeyBindingHelper.registerKeyBinding(
                new KeyBinding("key.viento-hud.stopwatch_reset", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_UNKNOWN, "category.viento-hud"));
        timerKey = KeyBindingHelper.registerKeyBinding(
                new KeyBinding("key.viento-hud.timer", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_UNKNOWN, "category.viento-hud"));
        Commands.register();

        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            while (menuKey.wasPressed()) {
                mc.setScreen(new MenuScreen(mc.currentScreen));
            }
            while (stopwatchKey.wasPressed()) Timers.stopwatchToggle();
            while (stopwatchResetKey.wasPressed()) Timers.stopwatchReset();
            while (timerKey.wasPressed()) Timers.timerToggle();
            Timers.tick(mc);
            Shots.tick();
            Modules.updateServer(mc);
            Modules.ZOOM.held = Modules.ZOOM.active() && zoomKey.isPressed() && mc.currentScreen == null;
            Modules.FULLBRIGHT.sync(mc);
            Modules.TOGGLE_SNEAK.sync(mc);
            for (HudModule m : Modules.ALL) {
                if (m.active()) m.tick(mc);
            }
        });

        // Client-side attack hook: only reads the hit for Combo / Reach displays.
        AttackEntityCallback.EVENT.register((player, world, hand, entity, hit) -> {
            if (world.isClient()) {
                if (Modules.COMBO.active()) Modules.COMBO.onHit();
                if (Modules.REACH.active()) Modules.REACH.onHit(player, entity);
            }
            return ActionResult.PASS;
        });

        HudRenderCallback.EVENT.register((ctx, tickCounter) -> {
            MinecraftClient mc = MinecraftClient.getInstance();
            if (mc.options.hudHidden || mc.getDebugHud().shouldShowDebugHud() || mc.player == null) return;
            if (mc.currentScreen instanceof EditScreen) return; // the editor draws them itself
            for (HudModule m : Modules.ALL) {
                if (m.active() && m.hasHud()) m.renderScaled(ctx, mc);
            }
        });

        LOG.info("Viento HUD loaded ({} modules, {} mode)", Modules.ALL.size(), Modules.lightMode ? "light" : "normal");
    }
}
