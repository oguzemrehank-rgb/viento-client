package gg.viento.hud.mixin;

import gg.viento.hud.Clicks;
import net.minecraft.client.MouseHandler;
import net.minecraft.client.input.MouseButtonInfo;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Feeds raw mouse presses to the CPS counter (works at any frame rate). */
@Mixin(MouseHandler.class)
public abstract class MouseMixin {
    @Inject(method = "onButton", at = @At("HEAD"))
    private void viento$click(long handle, MouseButtonInfo info, int action, CallbackInfo ci) {
        if (action == 1) {
            // 26.x uses SDL numbering (left = 1, right = 3); Clicks expects 0 = left, 1 = right.
            int b = info.button();
            if (b == com.mojang.blaze3d.platform.InputConstants.MOUSE_BUTTON_LEFT) Clicks.press(0);
            else if (b == com.mojang.blaze3d.platform.InputConstants.MOUSE_BUTTON_RIGHT) Clicks.press(1);
        }
    }
}
