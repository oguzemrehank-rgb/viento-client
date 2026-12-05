package gg.viento.hud.mixin;

import gg.viento.hud.Modules;
import gg.viento.hud.Shots;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** PrtScn fix (no pause menu while the snipping overlay has focus) and the F2 Copy/Save chooser. */
@Mixin(Minecraft.class)
public abstract class MinecraftMixin {
    @Inject(method = "pauseIfInactive", at = @At("HEAD"), cancellable = true, require = 0)
    private void viento$snip(CallbackInfo ci) {
        Shots.frame((Minecraft) (Object) this);
        if (Shots.suppressPause()) ci.cancel();
    }

    @Inject(method = "handleGlobalKeyPress", at = @At(value = "INVOKE",
            target = "Lnet/minecraft/client/Screenshot;grab(Lnet/minecraft/client/Minecraft;Z)V"), cancellable = true, require = 0)
    private void viento$f2(com.mojang.blaze3d.platform.InputConstants.Key key, boolean controlDown, CallbackInfoReturnable<Boolean> cir) {
        Minecraft mc = (Minecraft) (Object) this;
        if (Modules.F2_SHOT.active() && mc.player != null) {
            Shots.captureF2(mc);
            cir.setReturnValue(true);
        }
    }
}
