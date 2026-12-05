package gg.viento.hud.mixin;

import gg.viento.hud.Modules;
import net.minecraft.client.render.Camera;
import net.minecraft.client.render.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Zoom: divides the field of view while the zoom key is held. */
@Mixin(GameRenderer.class)
public abstract class GameRendererMixin {
    /** PrtScn fix: watch the snipping keys every frame. */
    @Inject(method = "render", at = @At("HEAD"), require = 0)
    private void viento$snipPoll(net.minecraft.client.render.RenderTickCounter counter, boolean tick, org.spongepowered.asm.mixin.injection.callback.CallbackInfo ci) {
        gg.viento.hud.Shots.frame(net.minecraft.client.MinecraftClient.getInstance());
    }

    /** PrtScn fix: no pause menu while the Windows snipping overlay has the focus. */
    @org.spongepowered.asm.mixin.injection.Redirect(method = "render", require = 0, at = @At(value = "FIELD",
            target = "Lnet/minecraft/client/option/GameOptions;pauseOnLostFocus:Z", opcode = org.objectweb.asm.Opcodes.GETFIELD))
    private boolean viento$pauseOnLostFocus(net.minecraft.client.option.GameOptions options) {
        return options.pauseOnLostFocus && !gg.viento.hud.Shots.suppressPause();
    }

    /** "No hurt cam": skip the camera shake when taking damage. */
    @Inject(method = "tiltViewWhenHurt", at = @At("HEAD"), cancellable = true, require = 0)
    private void viento$noHurtCam(net.minecraft.client.util.math.MatrixStack matrices, float tickDelta, org.spongepowered.asm.mixin.injection.callback.CallbackInfo ci) {
        if (Modules.NO_HURTCAM.active()) ci.cancel();
    }

    @Inject(method = "getFov", at = @At("RETURN"), cancellable = true)
    private void viento$zoom(Camera camera, float tickDelta, boolean changingFov, CallbackInfoReturnable<Float> cir) {
        if (Modules.ZOOM.held) {
            cir.setReturnValue(cir.getReturnValueF() / 4.0f);
        }
    }
}
