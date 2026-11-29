package gg.viento.hud.mixin;

import gg.viento.hud.Clicks;
import net.minecraft.client.Mouse;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Feeds raw mouse presses to the CPS counter (works at any frame rate). */
@Mixin(Mouse.class)
public abstract class MouseMixin {
    @Inject(method = "onMouseButton", at = @At("HEAD"))
    private void viento$click(long window, int button, int action, int mods, CallbackInfo ci) {
        if (action == 1) {
            Clicks.press(button);
        }
    }
}
