package gg.viento.hud;

import gg.viento.hud.screen.MenuScreen;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.HudRenderCallback;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.client.util.InputUtil;
import org.lwjgl.glfw.GLFW;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class VientoHud implements ClientModInitializer {
    public static final Logger LOG = LoggerFactory.getLogger("viento-hud");

    private static KeyBinding menuKey;
    private static KeyBinding zoomKey;

    @Override
    public void onInitializeClient() {
        Config.load();

        menuKey = KeyBindingHelper.registerKeyBinding(
                new KeyBinding("key.viento-hud.menu", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_RIGHT_SHIFT, "category.viento-hud"));
        zoomKey = KeyBindingHelper.registerKeyBinding(
                new KeyBinding("key.viento-hud.zoom", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_C, "category.viento-hud"));

        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            while (menuKey.wasPressed()) {
                mc.setScreen(new MenuScreen(mc.currentScreen));
            }
            Modules.ZOOM.active = Modules.ZOOM.enabled && zoomKey.isPressed() && mc.currentScreen == null;
            for (HudModule m : Modules.ALL) {
                if (m.enabled) m.tick(mc);
            }
        });

        HudRenderCallback.EVENT.register((ctx, tickCounter) -> {
            MinecraftClient mc = MinecraftClient.getInstance();
            if (mc.options.hudHidden || mc.getDebugHud().shouldShowDebugHud() || mc.player == null) return;
            if (mc.currentScreen instanceof gg.viento.hud.screen.EditScreen) return; // the editor draws them itself
            for (HudModule m : Modules.ALL) {
                if (m.enabled && m.hasHud()) m.render(ctx, mc);
            }
        });

        LOG.info("Viento HUD loaded ({} modules)", Modules.ALL.size());
    }
}
