package gg.viento.hud.mixin;

import net.minecraft.client.OptionInstance;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** Lets Fullbright set gamma above the slider's 0..1 range. */
@Mixin(OptionInstance.class)
public interface SimpleOptionAccessor {
    @Accessor("value")
    void viento$setValue(Object value);
}
