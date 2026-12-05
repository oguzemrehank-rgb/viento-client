package gg.viento.hud.mixin;

import gg.viento.hud.Modules;
import gg.viento.hud.Shots;
import net.minecraft.client.Keyboard;
import net.minecraft.client.MinecraftClient;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** F2: keep the shot in memory and offer Copy / Save in chat (see Shots). */
@Mixin(Keyboard.class)
public abstract class KeyboardMixin {
    @Shadow @Final private MinecraftClient client;

    @Inject(method = "onKey", at = @At(value = "INVOKE",
            target = "Lnet/minecraft/client/util/ScreenshotRecorder;saveScreenshot(Ljava/io/File;Lnet/minecraft/client/gl/Framebuffer;Ljava/util/function/Consumer;)V"),
            cancellable = true, require = 0)
    private void viento$f2(long window, int key, int scancode, int action, int modifiers, CallbackInfo ci) {
        if (Modules.F2_SHOT.active() && client.player != null) {
            Shots.captureF2(client);
            ci.cancel();
        }
    }
}
