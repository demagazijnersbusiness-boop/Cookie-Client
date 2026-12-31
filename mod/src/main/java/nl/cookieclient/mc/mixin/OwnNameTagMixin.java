package nl.cookieclient.mc.mixin;

import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.Avatar;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Shows your own name tag (third person, F5). The game normally hides it. */
@Mixin(targets = "net.minecraft.client.renderer.entity.player.AvatarRenderer")
public abstract class OwnNameTagMixin {
    @Inject(method = "shouldShowName(Lnet/minecraft/world/entity/Avatar;D)Z",
            at = @At("HEAD"), cancellable = true)
    private void cookieclient$own(Avatar entity, double distance,
            CallbackInfoReturnable<Boolean> info) {
        var minecraft = Minecraft.getInstance();
        // Not in menus: the player picture in the inventory stays clean.
        if (entity == minecraft.player && !minecraft.gui.hud.isHidden()
                && minecraft.gui.screen() == null && !entity.isInvisible()) {
            info.setReturnValue(true);
        }
    }
}
