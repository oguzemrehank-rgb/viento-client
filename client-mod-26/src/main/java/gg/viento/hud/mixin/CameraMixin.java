package gg.viento.hud.mixin;

import gg.viento.hud.Modules;
import net.minecraft.client.Camera;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Zoom: divides the field of view while the zoom key is held. */
@Mixin(Camera.class)
public abstract class CameraMixin {
    @Inject(method = "calculateFov", at = @At("RETURN"), cancellable = true)
    private void viento$zoom(float partialTicks, CallbackInfoReturnable<Float> cir) {
        if (Modules.ZOOM.held) {
            cir.setReturnValue(cir.getReturnValueF() / 4.0f);
        }
    }
}
