package gg.viento.hud;

import com.mojang.blaze3d.platform.InputConstants;
import gg.viento.hud.screen.EditScreen;
import gg.viento.hud.screen.MenuScreen;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElement;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;
import net.minecraft.world.InteractionResult;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class VientoHud implements ClientModInitializer {
    public static final Logger LOG = LoggerFactory.getLogger("viento-hud");

    private static KeyMapping menuKey;
    private static KeyMapping zoomKey;
    private static KeyMapping stopwatchKey;
    private static KeyMapping stopwatchResetKey;
    private static KeyMapping timerKey;

    @Override
    public void onInitializeClient() {
        Config.loadLauncherMode();
        Config.load();

        KeyMapping.Category category = KeyMapping.Category.register(Identifier.fromNamespaceAndPath("viento-hud", "main"));
        menuKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.viento-hud.menu", InputConstants.Type.KEYBOARD, InputConstants.KEY_RSHIFT, category));
        zoomKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.viento-hud.zoom", InputConstants.Type.KEYBOARD, InputConstants.KEY_C, category));
        stopwatchKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.viento-hud.stopwatch", InputConstants.Type.KEYBOARD, InputConstants.UNKNOWN.getValue(), category));
        stopwatchResetKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.viento-hud.stopwatch_reset", InputConstants.Type.KEYBOARD, InputConstants.UNKNOWN.getValue(), category));
        timerKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.viento-hud.timer", InputConstants.Type.KEYBOARD, InputConstants.UNKNOWN.getValue(), category));
        Commands.register();

        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            while (menuKey.consumeClick()) {
                mc.gui.setScreen(new MenuScreen(mc.gui.screen()));
            }
            while (stopwatchKey.consumeClick()) Timers.stopwatchToggle();
            while (stopwatchResetKey.consumeClick()) Timers.stopwatchReset();
            while (timerKey.consumeClick()) Timers.timerToggle();
            Timers.tick(mc);
            Shots.tick();
            Modules.updateServer(mc);
            Modules.ZOOM.held = Modules.ZOOM.active() && zoomKey.isDown() && mc.gui.screen() == null;
            Modules.FULLBRIGHT.sync(mc);
            Modules.TOGGLE_SNEAK.sync(mc);
            for (HudModule m : Modules.ALL) {
                if (m.active()) m.tick(mc);
            }
        });

        // Client-side attack hook: only reads the hit for Combo / Reach displays.
        AttackEntityCallback.EVENT.register((player, level, hand, entity, hit) -> {
            if (level.isClientSide()) {
                if (Modules.COMBO.active()) Modules.COMBO.onHit();
                if (Modules.REACH.active()) Modules.REACH.onHit(player, entity);
            }
            return InteractionResult.PASS;
        });

        HudElementRegistry.addLast(Identifier.fromNamespaceAndPath("viento-hud", "modules"), (ctx, delta) -> {
            Minecraft mc = Minecraft.getInstance();
            if (mc.gui.hud.isHidden() || mc.getDebugOverlay().showDebugScreen() || mc.player == null) return;
            if (mc.gui.screen() instanceof EditScreen) return; // the editor draws them itself
            for (HudModule m : Modules.ALL) {
                if (m.active() && m.hasHud()) m.renderScaled(ctx, mc);
            }
        });

        // Vanilla HUD parts that modules hide or replace (no mixins needed on 26.x).
        HudElementRegistry.replaceElement(VanillaHudElements.BOSS_BAR, orig -> hideWhen(orig, () -> Modules.HIDE_BOSSBAR.active()));
        HudElementRegistry.replaceElement(VanillaHudElements.SCOREBOARD, orig -> hideWhen(orig, () -> Modules.HIDE_SCOREBOARD.active()));
        HudElementRegistry.replaceElement(VanillaHudElements.CROSSHAIR, orig -> (ctx, delta) -> {
            if (Modules.CROSSHAIR.active()) Crosshair.draw(ctx, Minecraft.getInstance());
            else orig.extractRenderState(ctx, delta);
        });

        LOG.info("Viento HUD loaded ({} modules, {} mode)", Modules.ALL.size(), Modules.lightMode ? "light" : "normal");
    }

    private static HudElement hideWhen(HudElement orig, java.util.function.BooleanSupplier hide) {
        return (ctx, delta) -> {
            if (!hide.getAsBoolean()) orig.extractRenderState(ctx, delta);
        };
    }
}
