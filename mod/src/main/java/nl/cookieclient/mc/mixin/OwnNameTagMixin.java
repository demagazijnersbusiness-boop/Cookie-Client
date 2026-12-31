package nl.cookieclient.mc.mixin;

import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.LivingEntity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Shows your own name tag (third person, F5). The game normally hides it. */
@Mixin(targets = "net.minecraft.client.renderer.entity.LivingEntityRenderer")
public abstract class OwnNameTagMixin {
    @Inject(method = "shouldShowName(Lnet/minecraft/world/entity/LivingEntity;D)Z",
            at = @At("HEAD"), cancellable = true)
    private void cookieclient$own(LivingEntity entity, double distance,
            CallbackInfoReturnable<Boolean> info) {
        var minecraft = Minecraft.getInstance();
        // Not in menus: the player picture in the inventory stays clean.
        if (entity == minecraft.player && minecraft.gui.screen() == null && !entity.isInvisible()) {
            info.setReturnValue(true);
        }
    }
}
