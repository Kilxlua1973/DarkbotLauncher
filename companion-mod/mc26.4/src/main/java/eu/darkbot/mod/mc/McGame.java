package eu.darkbot.mod.mc;

import com.mojang.authlib.minecraft.UserApiService;
import com.mojang.authlib.services.FriendsService;
import com.mojang.authlib.services.MinecraftServicesDiscoveryService;
import com.mojang.authlib.services.signaling.MinecraftServicesSignalingService;
import com.mojang.blaze3d.Blaze3D;
import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.realmsclient.client.RealmsClient;
import com.mojang.realmsclient.gui.RealmsDataFetcher;
import eu.darkbot.mod.Core;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.Game;
import eu.darkbot.mod.Keys;
import eu.darkbot.mod.link.Launcher;
import eu.darkbot.mod.mixin.MinecraftAccess;
import eu.darkbot.mod.mixin.RealmsClientAccess;
import eu.darkbot.mod.ui.Picture;
import eu.darkbot.mod.ui.View;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import net.minecraft.SharedConstants;
import net.minecraft.client.CameraType;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.User;
import net.minecraft.client.gui.Hud;
import net.minecraft.client.gui.screens.ChatScreen;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.social.PlayerSocialManager;
import net.minecraft.client.gui.screens.social.RemoteFriendListUpdateHandler;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.multiplayer.ProfileKeyPairManager;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.chat.report.ReportEnvironment;
import net.minecraft.client.multiplayer.chat.report.ReportingContext;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.resources.sounds.SimpleSoundInstance;
import net.minecraft.client.telemetry.ClientTelemetryManager;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.network.chat.Component;
import net.minecraft.server.packs.repository.Pack;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.util.Util;
import net.minecraft.world.effect.MobEffect;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.decoration.ArmorStand;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.storage.LevelResource;
import net.minecraft.world.phys.Vec3;

/** Minecraft 26.4 as the common part sees it. */
public final class McGame implements Game {
    private static final EquipmentSlot[] WORN = {EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET};
    private final Minecraft mc = Minecraft.getInstance();
    private List<Gear> sampleArmor;
    private List<Effect> sampleEffects;
    private List<Label> labels = List.of();
    private long labelsAt;

    private MinecraftAccess inside() {
        return (MinecraftAccess) mc;
    }

    @Override
    public String version() {
        return SharedConstants.getCurrentVersion().name();
    }

    @Override
    public Path folder() {
        return mc.gameDirectory.toPath().resolve("config").resolve("darkbot");
    }

    @Override
    public boolean german() {
        return mc.options.languageCode.startsWith("de_") || mc.options.languageCode.equals("nds_de");
    }

    @Override
    public boolean inWorld() {
        return mc.level != null && mc.player != null;
    }

    @Override
    public boolean windowOpen() {
        return mc.gui.screen() != null || mc.gui.overlay() != null;
    }

    @Override
    public int fps() {
        return mc.getFps();
    }

    @Override
    public int ping() {
        if (mc.getConnection() == null || mc.hasSingleplayerServer() || mc.player == null) return -1;
        PlayerInfo me = mc.getConnection().getPlayerInfo(mc.player.getUUID());
        return me == null ? -1 : me.getLatency();
    }

    @Override
    public double x() {
        return mc.player.getX();
    }

    @Override
    public double y() {
        return mc.player.getY();
    }

    @Override
    public double z() {
        return mc.player.getZ();
    }

    @Override
    public float yaw() {
        return mc.player.getYRot();
    }

    @Override
    public float pitch() {
        return mc.player.getXRot();
    }

    @Override
    public long day() {
        return Math.floorDiv(mc.level.getOverworldClockTime(), 24_000L);
    }

    @Override
    public int dayTicks() {
        return (int) Math.floorMod(mc.level.getOverworldClockTime(), 24_000L);
    }

    @Override
    public String biome() {
        return mc.level.getBiome(mc.player.blockPosition()).unwrapKey()
            .map(key -> Component.translatable("biome." + key.identifier().getNamespace() + "." + key.identifier().getPath()).getString())
            .orElse("");
    }

    @Override
    public String dimension() {
        return mc.level.dimension().identifier().toString();
    }

    private BlockPos feet() {
        return mc.player.blockPosition();
    }

    @Override
    public int blockLight() {
        return mc.level.getBrightness(LightLayer.BLOCK, feet());
    }

    @Override
    public int skyLight() {
        return mc.level.getBrightness(LightLayer.SKY, feet());
    }

    @Override
    public float saturation() {
        return mc.player.getFoodData().getSaturationLevel();
    }

    private Gear gear(ItemStack stack) {
        int total = 0;
        Inventory all = mc.player == null ? null : mc.player.getInventory();
        for (int i = 0; all != null && i < all.getContainerSize(); i++) if (all.getItem(i).getItem() == stack.getItem()) total += all.getItem(i).getCount();
        int max = stack.isDamageableItem() ? stack.getMaxDamage() : 0;
        return new Gear(stack, stack.getHoverName().getString(), stack.getCount(), total, max - stack.getDamageValue(), max);
    }

    @Override
    public List<Gear> armor() {
        List<Gear> found = new ArrayList<>(4);
        for (EquipmentSlot slot : WORN) {
            ItemStack stack = mc.player.getItemBySlot(slot);
            if (!stack.isEmpty()) found.add(gear(stack));
        }
        return found;
    }

    @Override
    public Gear mainHand() {
        ItemStack stack = mc.player.getMainHandItem();
        return stack.isEmpty() ? null : gear(stack);
    }

    @Override
    public Gear offHand() {
        ItemStack stack = mc.player.getOffhandItem();
        return stack.isEmpty() ? null : gear(stack);
    }

    private static Effect effect(Holder<MobEffect> kind, int level, int ticks) {
        return new Effect(Hud.getMobEffectSprite(kind), kind.value().getDisplayName().getString(), level, ticks, kind.value().isBeneficial());
    }

    @Override
    public List<Effect> effects() {
        List<Effect> found = new ArrayList<>();
        for (MobEffectInstance e : mc.player.getActiveEffects()) {
            found.add(effect(e.getEffect(), e.getAmplifier() + 1, e.isInfiniteDuration() ? -1 : e.getDuration()));
        }
        return found;
    }

    @Override
    public List<Gear> sampleArmor() {
        if (sampleArmor == null) {
            sampleArmor = List.of(
                gear(new ItemStack(Items.DIAMOND_HELMET)),
                gear(new ItemStack(Items.DIAMOND_CHESTPLATE)),
                gear(new ItemStack(Items.DIAMOND_LEGGINGS)),
                gear(new ItemStack(Items.DIAMOND_BOOTS)));
        }
        return sampleArmor;
    }

    @Override
    public List<Effect> sampleEffects() {
        if (sampleEffects == null) sampleEffects = List.of(effect(MobEffects.SPEED, 2, 1500), effect(MobEffects.POISON, 1, 140));
        return sampleEffects;
    }

    @Override
    public List<String> packs() {
        List<String> found = new ArrayList<>();
        for (Pack p : mc.getResourcePackRepository().getSelectedPacks()) if (!p.isRequired()) found.add(0, p.getTitle().getString());
        return found;
    }

    @Override
    public float shieldWait() {
        ItemStack shield = mc.player.getOffhandItem().getItem() == Items.SHIELD ? mc.player.getOffhandItem() : mc.player.getMainHandItem();
        return shield.getItem() == Items.SHIELD ? mc.player.getCooldowns().getCooldownPercent(shield, 0) : -1;
    }

    private KeyMapping mapping(Move move) {
        return switch (move) {
            case FORWARD -> mc.options.keyUp;
            case LEFT -> mc.options.keyLeft;
            case BACK -> mc.options.keyDown;
            case RIGHT -> mc.options.keyRight;
            case JUMP -> mc.options.keyJump;
            case SNEAK -> mc.options.keyShift;
            case SPRINT -> mc.options.keySprint;
            case ATTACK -> mc.options.keyAttack;
            case USE -> mc.options.keyUse;
        };
    }

    @Override
    public boolean pressed(Move move) {
        return mapping(move).isDown();
    }

    @Override
    public void hold(Move move, boolean down) {
        KeyMapping key = mapping(move);
        if (key.isDown() == down) return;
        key.setDown(down);
        // With „toggle“ in the options every „down“ turns it round, and „up“ does nothing.
        if (key.isDown() != down) key.setDown(!down);
    }

    private static InputConstants.Key key(int code) {
        return code >= Keys.MOUSE
            ? InputConstants.Type.MOUSE.getOrCreate(Codes.toButton(code - Keys.MOUSE))
            : InputConstants.Type.KEYBOARD.getOrCreate(Codes.toKey(code));
    }

    @Override
    public boolean isKey(Move move, int code) {
        return code != Keys.NONE && mapping(move).matches(key(code));
    }

    @Override
    public int camera() {
        return mc.options.getCameraType().ordinal();
    }

    @Override
    public void camera(int mode) {
        mc.options.setCameraType(CameraType.values()[mode]);
    }

    @Override
    public double health() {
        return mc.player.getHealth();
    }

    @Override
    public List<Label> labels() {
        boolean tnt = Features.TNT_TIME.on();
        boolean health = Features.HEALTH.on();
        boolean items = Features.ITEM_NAMES.on();
        if (!tnt && !health && !items) return List.of();
        // Looking through walls costs time: once a tick is enough.
        if (mc.level.getGameTime() == labelsAt) return labels;
        labelsAt = mc.level.getGameTime();
        List<Label> found = new ArrayList<>();
        for (Entity e : mc.level.entitiesForRendering()) {
            if (e == mc.player || mc.player.distanceTo(e) > 24) continue;
            String text = null;
            int colour = 0xFFF5F1F2;
            if (tnt && e instanceof PrimedTnt t) {
                text = String.format(Locale.ROOT, "%.1f s", t.getFuse() / 20f);
                colour = t.getFuse() < 20 ? 0xFFFF2D46 : 0xFFFBBF24;
            } else if (items && e instanceof ItemEntity i) {
                text = (i.getItem().getCount() > 1 ? i.getItem().getCount() + " × " : "") + i.getItem().getHoverName().getString();
            } else if (health && e instanceof LivingEntity l && !(e instanceof ArmorStand) && !l.isInvisibleTo(mc.player) && l.isAlive()) {
                text = String.format(Locale.ROOT, "%.0f / %.0f ♥", Math.ceil(l.getHealth()), l.getMaxHealth());
                float share = l.getHealth() / Math.max(1, l.getMaxHealth());
                colour = share > 0.6 ? 0xFF4ADE80 : share > 0.3 ? 0xFFFBBF24 : 0xFFFF2D46;
            }
            if (text == null || !mc.player.hasLineOfSight(e)) continue;
            found.add(new Label(e.getX(), e.getY() + e.getBbHeight() + (e instanceof ItemEntity ? 0.4 : 0.75), e.getZ(), text, colour));
        }
        labels = found;
        return found;
    }

    @Override
    public String server() {
        ServerData server = mc.getCurrentServer();
        return mc.hasSingleplayerServer() || server == null ? null : server.ip;
    }

    @Override
    public String realm() {
        return mc.hasSingleplayerServer() ? null : Connection.realm();
    }

    @Override
    public String world() {
        if (mc.getSingleplayerServer() == null) return null;
        Path root = mc.getSingleplayerServer().getWorldPath(LevelResource.ROOT).normalize();
        return root.getFileName() == null ? "" : root.getFileName().toString();
    }

    @Override
    public Spot spot(double x, double y, double z) {
        Vec3 there = new Vec3(x, y, z);
        Vec3 away = there.subtract(mc.gameRenderer.mainCamera().position());
        var ahead = mc.gameRenderer.mainCamera().forwardVector();
        if (away.x * ahead.x() + away.y * ahead.y() + away.z * ahead.z() <= 0.1) return null;
        Vec3 at = mc.gameRenderer.projectPointToScreen(there);
        if (Math.abs(at.x) > 1.2 || Math.abs(at.y) > 1.2) return null;
        return new Spot(
            (float) ((at.x + 1) / 2 * mc.getWindow().getGuiScaledWidth()),
            (float) ((1 - at.y) / 2 * mc.getWindow().getGuiScaledHeight()),
            away.length());
    }

    @Override
    public String letter(int code) {
        return code >= Keys.MOUSE || Codes.toKey(code) == 0 ? null : key(code).getDisplayName().getString();
    }

    @Override
    public List<String> players() {
        if (mc.getConnection() == null) return List.of();
        return mc.getConnection().getOnlinePlayers().stream().map(p -> p.getProfile().name()).filter(n -> !n.equals(accountName())).toList();
    }

    @Override
    public Picture read(String file) {
        return picture("file/" + file, file);
    }

    static Picture picture(String id, String file) {
        try (InputStream in = Files.newInputStream(Path.of(file)); NativeImage image = NativeImage.read(in)) {
            int[] argb = new int[image.getWidth() * image.getHeight()];
            for (int y = 0; y < image.getHeight(); y++) {
                for (int x = 0; x < image.getWidth(); x++) argb[y * image.getWidth() + x] = image.getPixel(x, y);
            }
            return new Picture(id, image.getWidth(), image.getHeight(), argb);
        } catch (IOException | RuntimeException e) {
            Hooks.LOG.warn("[DarkBot] This picture cannot be read: {}", e.getClass().getSimpleName());
            return null;
        }
    }

    @Override
    public void write(String text) {
        mc.gui.setScreen(new ChatScreen(text, false));
    }

    @Override
    public boolean muted(String uuid) {
        return mc.getPlayerSocialManager().isHidden(McCanvas.uuid(uuid));
    }

    @Override
    public void mute(String uuid, boolean yes) {
        if (yes) mc.getPlayerSocialManager().hidePlayer(McCanvas.uuid(uuid));
        else mc.getPlayerSocialManager().showPlayer(McCanvas.uuid(uuid));
    }

    @Override
    public void say(String text) {
        LocalPlayer me = mc.player;
        if (me == null) return;
        if (text.startsWith("/")) me.connection.sendCommand(text.substring(1));
        else me.connection.sendChat(text);
    }

    @Override
    public void message(String text) {
        if (mc.player != null) mc.player.sendOverlayMessage(Component.literal(text));
    }

    @Override
    public void show(View view) {
        Screen now = mc.gui.screen();
        // One of ours after another of ours: Esc leads out of both.
        Screen before = now instanceof ViewScreen ours ? ours.before() : now;
        mc.gui.setScreen(view == null ? before : new ViewScreen(view, before));
    }

    @Override
    public void connect(String address) {
        Screen back = mc.gui.screen() == null ? new TitleScreen() : mc.gui.screen();
        ServerData server = new ServerData("DarkCraft", address, ServerData.Type.OTHER);
        ConnectScreen.startConnecting(back, mc, ServerAddress.parseString(address), server, false, null);
    }

    @Override
    public String accountName() {
        return mc.getUser().getName();
    }

    @Override
    public String accountId() {
        return mc.getUser().getProfileId().toString();
    }

    /** What the game sets up for an account at its start, once more for another one. */
    private record Signed(User user, UserApiService api, UserApiService.UserProperties properties, FriendsService friends, MinecraftServicesSignalingService signals) {}

    @Override
    public CompletableFuture<Void> use(Launcher.Session s) {
        User user = new User(s.name(), McCanvas.uuid(s.uuid()), s.token(), some(s.xuid()), some(s.clientId()));
        return CompletableFuture.supplyAsync(() -> {
            var services = MinecraftServicesDiscoveryService.create(mc.getProxy(), false, SharedConstants.getCurrentVersion().id());
            UserApiService api = services.createUserApiService(s.token());
            return new Signed(user, api, properties(api), services.createFriendsService(s.token()), services.createSignalingService(s.token()));
        }, Util.nonCriticalIoPool()).thenAcceptAsync(this::use, mc);
    }

    /** Fetched beside the game, which asks for them at once and would stand still until they come. */
    private static UserApiService.UserProperties properties(UserApiService api) {
        try {
            return api.fetchProperties();
        } catch (Exception e) {
            return UserApiService.OFFLINE_PROPERTIES;
        }
    }

    private static Optional<String> some(String s) {
        return s == null || s.isBlank() ? Optional.empty() : Optional.of(s);
    }

    private void use(Signed to) {
        if (mc.level != null) {
            to.signals.close();
            throw new IllegalStateException("in a world");
        }
        MinecraftAccess in = inside();
        mc.getPlayerSocialManager().stopOnlineMode();
        mc.getPlayerSocialManager().getPresenceHandler().sendOfflinePresence();
        in.darkbot$friendUpdates().close();
        if (in.darkbot$signals() != null) in.darkbot$signals().close();
        mc.getTelemetryManager().close();
        UserApiService api = to.api;
        User user = to.user;
        in.darkbot$user(user);
        in.darkbot$profile(CompletableFuture.supplyAsync(() -> mc.services().sessionService().fetchProfile(user.getProfileId(), true), Util.nonCriticalIoPool()));
        in.darkbot$userApi(api);
        in.darkbot$properties(CompletableFuture.completedFuture(to.properties));
        RemoteFriendListUpdateHandler updates = new RemoteFriendListUpdateHandler(to.friends, mc);
        in.darkbot$friendUpdates(updates);
        PlayerSocialManager social = new PlayerSocialManager(mc, api, to.friends, updates);
        in.darkbot$social(social);
        if (social.isFriendListEnabled()) updates.start();
        in.darkbot$telemetry(new ClientTelemetryManager(mc, api, user));
        in.darkbot$keys(ProfileKeyPairManager.create(api, user, mc.gameDirectory.toPath()));
        in.darkbot$reporting(ReportingContext.create(ReportEnvironment.local(), api));
        in.darkbot$signals(to.signals);
        to.signals.addPresenceListener(social.getPresenceHandler()::updatePresenceWith);
        to.signals.addFriendsListener(update -> updates.applyFriendUpdate(update.updateType(), update.friendDto()));
        to.signals.start();
        RealmsClientAccess.darkbot$instance(null);
        in.darkbot$realms(new RealmsDataFetcher(RealmsClient.getOrCreate(mc)));
        mc.updateTitle();
    }

    @Override
    public void copy(String text) {
        mc.keyboardHandler.setClipboard(text);
    }

    @Override
    public String pasted() {
        return mc.keyboardHandler.getClipboard();
    }

    @Override
    public void clickSound() {
        mc.getSoundManager().play(SimpleSoundInstance.forUI(SoundEvents.UI_BUTTON_CLICK));
    }

    @Override
    public void cleanShot() {
        Hooks.shootClean();
    }

    @Override
    public void openFolder(String name) {
        Path folder = mc.gameDirectory.toPath().resolve(name).normalize();
        if (!folder.startsWith(mc.gameDirectory.toPath().normalize())) return;
        try {
            Files.createDirectories(folder);
            Blaze3D.openPath(folder);
        } catch (java.io.IOException e) {
            Core.game().message(e.getClass().getSimpleName());
        }
    }
}
