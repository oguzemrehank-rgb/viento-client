package gg.viento.hud.mixin;

import gg.viento.hud.Modules;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import net.minecraft.ChatFormatting;
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** Chat timestamps: "[14:05] message". */
@Mixin(ChatComponent.class)
public abstract class ChatHudMixin {
    private static final DateTimeFormatter VIENTO_FMT = DateTimeFormatter.ofPattern("HH:mm");

    @ModifyVariable(method = "addMessage", at = @At("HEAD"), argsOnly = true, ordinal = 0, require = 0)
    private Component viento$timestamp(Component message) {
        if (!Modules.CHAT_TIME.active()) return message;
        return Component.literal("[" + LocalTime.now().format(VIENTO_FMT) + "] ").withStyle(ChatFormatting.GRAY).append(message);
    }
}
