package gg.viento.hud.mixin;

import gg.viento.hud.HudModule;
import gg.viento.hud.Modules;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.hud.InGameHud;
import net.minecraft.client.render.RenderTickCounter;
import net.minecraft.scoreboard.ScoreboardObjective;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Hide scoreboard and custom crosshair. require = 0: if a target moves, only that feature is skipped. */
@Mixin(InGameHud.class)
public abstract class InGameHudMixin {
    @Inject(
            method = "renderScoreboardSidebar(Lnet/minecraft/client/gui/DrawContext;Lnet/minecraft/scoreboard/ScoreboardObjective;)V",
            at = @At("HEAD"), cancellable = true, require = 0)
    private void viento$hideScoreboard(DrawContext context, ScoreboardObjective objective, CallbackInfo ci) {
        if (Modules.HIDE_SCOREBOARD.active()) ci.cancel();
    }

    @Inject(method = "renderCrosshair", at = @At("HEAD"), cancellable = true, require = 0)
    private void viento$crosshair(DrawContext ctx, RenderTickCounter tickCounter, CallbackInfo ci) {
        if (!Modules.CROSSHAIR.active()) return;
        MinecraftClient mc = MinecraftClient.getInstance();
        ci.cancel();
        if (!mc.options.getPerspective().isFirstPerson() || mc.options.hudHidden) return;
        int cx = ctx.getScaledWindowWidth() / 2;
        int cy = ctx.getScaledWindowHeight() / 2;
        int c = HudModule.ACCENT;
        // thin plus with a small gap, plus a center dot
        ctx.fill(cx - 6, cy, cx - 2, cy + 1, c);
        ctx.fill(cx + 2, cy, cx + 6, cy + 1, c);
        ctx.fill(cx, cy - 6, cx + 1, cy - 2, c);
        ctx.fill(cx, cy + 2, cx + 1, cy + 6, c);
        ctx.fill(cx, cy, cx + 1, cy + 1, c);
    }
}
