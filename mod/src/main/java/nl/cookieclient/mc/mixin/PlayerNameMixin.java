package nl.cookieclient.mc.mixin;

import net.minecraft.network.chat.Component;
import net.minecraft.world.entity.Entity;
import nl.cookieclient.mc.Badges;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** The name above a player's head. */
@Mixin(targets = "net.minecraft.world.entity.player.Player")
public abstract class PlayerNameMixin {
    @Inject(method = "getDisplayName", at = @At("RETURN"), cancellable = true)
    private void cookieclient$badge(CallbackInfoReturnable<Component> info) {
        Entity self = (Entity) (Object) this;
        // Only on screen: the built-in server must not send the logo to others.
        if (self.level().isClientSide()) {
            info.setReturnValue(Badges.prefix(info.getReturnValue(), self.getUUID()));
        }
    }
}
