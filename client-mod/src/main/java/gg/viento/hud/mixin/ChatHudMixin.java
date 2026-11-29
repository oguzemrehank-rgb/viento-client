package gg.viento.hud.mixin;

import gg.viento.hud.Modules;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import net.minecraft.client.gui.hud.ChatHud;
import net.minecraft.text.Text;
import net.minecraft.util.Formatting;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** Chat timestamps: "[14:05] message". */
@Mixin(ChatHud.class)
public abstract class ChatHudMixin {
    private static final DateTimeFormatter VIENTO_FMT = DateTimeFormatter.ofPattern("HH:mm");

    @ModifyVariable(method = "addMessage(Lnet/minecraft/text/Text;)V", at = @At("HEAD"), argsOnly = true, require = 0)
    private Text viento$timestamp(Text message) {
        if (!Modules.CHAT_TIME.active()) return message;
        return Text.literal("[" + LocalTime.now().format(VIENTO_FMT) + "] ").formatted(Formatting.GRAY).append(message);
    }
}
