package nl.cookieclient.mc.mixin;

import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.network.chat.Component;
import nl.cookieclient.mc.Badges;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** The name in the player list (Tab). */
@Mixin(targets = "net.minecraft.client.gui.components.PlayerTabOverlay")
public abstract class TabNameMixin {
    @Inject(method = "getNameForDisplay", at = @At("RETURN"), cancellable = true)
    private void cookieclient$badge(PlayerInfo player, CallbackInfoReturnable<Component> info) {
        info.setReturnValue(Badges.prefix(info.getReturnValue(), player.getProfile().id()));
    }
}
