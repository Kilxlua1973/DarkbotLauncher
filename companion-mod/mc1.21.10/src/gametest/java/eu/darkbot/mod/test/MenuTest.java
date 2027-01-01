package eu.darkbot.mod.test;

import com.mojang.blaze3d.platform.InputConstants;
import eu.darkbot.mod.Core;
import eu.darkbot.mod.Feature;
import eu.darkbot.mod.Features;
import eu.darkbot.mod.hud.Elements;
import eu.darkbot.mod.hud.HudElement;
import eu.darkbot.mod.mc.Connection;
import eu.darkbot.mod.mc.CornerButton;
import eu.darkbot.mod.mc.Hooks;
import eu.darkbot.mod.mc.Names;
import eu.darkbot.mod.mc.Sign;
import eu.darkbot.mod.ui.Editor;
import eu.darkbot.mod.ui.Menu;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Predicate;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.TestInput;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.ChatFormatting;
import net.minecraft.client.CameraType;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.components.debug.DebugScreenEntries;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.inventory.InventoryScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.ItemStack;
import org.lwjgl.glfw.GLFW;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Switches everything on once in the running game and takes a picture of it. What can be counted is checked here, the rest is
 * for the eye. One run shows everything: a step that fails is noted, and the next one follows.
 */
public final class MenuTest implements FabricClientGameTest {
    private static final Logger LOG = LoggerFactory.getLogger("DarkBot-Test");

    private final List<String> wrong = new ArrayList<>();
    private ClientGameTestContext game;
    private TestInput input;
    private TestSingleplayerContext world;
    private int x;
    private int y;
    private int z;

    private interface Step {
        void run() throws Exception;
    }

    private void step(String name, Step what) {
        LOG.info("== {}", name);
        try {
            what.run();
            String rests = game.computeOnClient(mc -> Features.all().stream().filter(Feature::faulty).map(f -> f.id).toList().toString());
            yes(rests.equals("[]"), "went wrong: " + rests);
        } catch (Throwable e) {
            LOG.error("== {} failed", name, e);
            wrong.add(name + ": " + e);
            picture("fehler-" + name.replaceAll("[^A-Za-z0-9]+", "-"));
        }
        // Whatever it was: the next step starts in the world, with everything as in the beginning.
        if (world != null) {
            game.runOnClient(mc -> {
                if (mc.screen != null) mc.setScreen(null);
                for (Feature f : Features.all()) f.reset();
                Features.SMOOTH.pace = 1;
                // The notes about new recipes would cover a quarter of every picture.
                Features.NO_POPUPS.set(true);
                mc.options.setCameraType(CameraType.FIRST_PERSON);
            });
            command("kill @e[type=!minecraft:player]", "tp @a ~x.5 ~y ~z.5 0 10");
            look(0, 10);
        }
    }

    private void yes(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }

    private void picture(String name) {
        game.waitTicks(3);
        game.takeScreenshot(name);
    }

    /**
     * What the game itself drew last. The pictures of the test are drawn in the middle of a tick, where Minecraft keeps
     * its lines (hitboxes) for the next real one.
     */
    private void frame(String name) {
        game.waitTicks(3);
        game.runOnClient(mc -> Screenshot.grab(mc.gameDirectory, name + ".png", mc.getMainRenderTarget(), 1, said -> {}));
        game.waitTicks(3);
    }

    private void on(Feature... features) {
        game.runOnClient(mc -> {
            for (Feature f : features) {
                yes(f.ready(), f.id + " is not there");
                f.set(true);
            }
        });
        game.waitTicks(3);
    }

    /** The own name as the player list shows it. */
    private String listed() {
        return game.computeOnClient(MenuTest::listedNow);
    }

    private static String listedNow(Minecraft mc) {
        return mc.gui.getTabList().getNameForDisplay(mc.getConnection().getPlayerInfo(mc.player.getUUID())).getString();
    }

    private void look(float yaw, float pitch) {
        game.runOnClient(mc -> {
            mc.player.setYRot(yaw);
            mc.player.setXRot(pitch);
        });
        game.waitTicks(2);
    }

    private void command(String... commands) {
        for (String c : commands) world.getServer().runCommand(c.replace("~x", "" + x).replace("~y", "" + y).replace("~z", "" + z));
        game.waitTicks(4);
    }

    private boolean screen(Predicate<Screen> is) {
        return game.computeOnClient(mc -> is.test(mc.screen));
    }

    /** With the real mouse, at a point in the coordinates of the window. */
    private void click(double gx, double gy, int button) {
        point(gx, gy);
        input.pressMouse(button);
        game.waitTicks(3);
    }

    /** In one of our windows, in their own measure: at 1280 × 720 it is 640 × 360. */
    private void view(double ux, double uy, int button) {
        input.setCursorPos(ux * 2, uy * 2);
        game.waitTicks(2);
        input.pressMouse(button);
        game.waitTicks(3);
    }

    private void point(double gx, double gy) {
        double scale = game.computeOnClient(mc -> (double) mc.getWindow().getGuiScale());
        input.setCursorPos(gx * scale, gy * scale);
        game.waitTicks(2);
    }

    private int width() {
        return game.computeOnClient(mc -> mc.getWindow().getGuiScaledWidth());
    }

    private int height() {
        return game.computeOnClient(mc -> mc.getWindow().getGuiScaledHeight());
    }

    private double[] corner(int which) {
        return game.computeOnClient(mc -> {
            int n = 0;
            for (GuiEventListener one : mc.screen.children()) {
                if (one instanceof CornerButton b && n++ == which) return new double[] {b.getX() + 5, b.getY() + 5};
            }
            throw new AssertionError("no button " + which);
        });
    }

    @Override
    public void runTest(ClientGameTestContext context) {
        game = context;
        input = context.getInput();
        input.resizeWindow(1280, 720);
        context.waitForScreen(TitleScreen.class);
        context.waitTicks(60);

        step("title", () -> {
            yes(context.computeOnClient(mc -> Hooks.active()), "the menu did not start");
            picture("01-titel");
            input.pressKey(InputConstants.KEY_RSHIFT);
            context.waitTicks(5);
        });
        step("accounts", () -> {
            double[] at = corner(0);
            click(at[0], at[1], InputConstants.MOUSE_BUTTON_LEFT);
            context.waitTicks(20);
            picture("02-konten");
            yes(Core.launcher().accounts().size() == 3, "accounts: " + Core.launcher().accounts());
            // The third one has to sign in again, the second one works.
            view(320, 180 - 110 + 30 + 2 * 27 + 12, InputConstants.MOUSE_BUTTON_LEFT);
            context.waitTicks(20);
            picture("03-konto-abgemeldet");
            yes(name().equals(FakeLauncher.ONE), "still the first: " + name());
            view(320, 180 - 110 + 30 + 27 + 12, InputConstants.MOUSE_BUTTON_LEFT);
            context.waitFor(mc -> mc.getUser().getName().equals(FakeLauncher.TWO), 400);
            context.waitTicks(10);
            picture("04-konto-gewechselt");
        });
        context.setScreen(TitleScreen::new);
        context.waitTicks(10);
        step("menu at the title", () -> {
            double[] at = corner(1);
            click(at[0], at[1], InputConstants.MOUSE_BUTTON_LEFT);
            picture("05-menue-vom-titel");
        });
        context.setScreen(() -> new JoinMultiplayerScreen(new TitleScreen()));
        step("server list", () -> picture("06-serverliste"));
        context.setScreen(TitleScreen::new);

        try (TestSingleplayerContext made = context.worldBuilder().create()) {
            made.getClientWorld().waitForChunksRender();
            world = made;
            int[] at = context.computeOnClient(mc -> new int[] {mc.player.getBlockX(), mc.player.getBlockY(), mc.player.getBlockZ()});
            x = at[0];
            y = at[1];
            z = at[2];
            inWorld();
            world = null;
        }
        context.waitForScreen(TitleScreen.class);
        step("connection lost", () -> {
            game.runOnClient(mc -> {
                Features.RECONNECT.set(true);
                Features.RECONNECT.seconds.set(3.0);
                // Nobody listens there: it must fail, and then count again.
                Connection.to(new ServerData("Probe", "127.0.0.1:1", ServerData.Type.OTHER));
            });
            game.setScreen(() -> new DisconnectedScreen(new TitleScreen(), Component.literal("Probe"), Component.translatable("disconnect.timeout")));
            game.waitTicks(10);
            picture("90-getrennt");
            Screen first = game.computeOnClient(mc -> mc.screen);
            game.waitFor(mc -> mc.screen != first, 200);
            game.waitFor(mc -> mc.screen instanceof DisconnectedScreen, 600);
            game.waitTicks(10);
            picture("91-wieder-getrennt");
        });
        game.setScreen(TitleScreen::new);
        step("the end", () -> yes(context.computeOnClient(mc -> Hooks.active()), "something of ours went wrong, see the log"));
        if (!wrong.isEmpty()) throw new AssertionError(wrong.size() + " steps failed:\n" + String.join("\n", wrong));
        LOG.info("== everything passed");
    }

    private String name() {
        return game.computeOnClient(mc -> mc.getUser().getName());
    }

    private void inWorld() {
        step("name in the world", () -> yes(game.computeOnClient(mc -> mc.player.getGameProfile().name()).equals(FakeLauncher.TWO), "plays as " + name()));
        game.runOnClient(mc -> Features.NO_POPUPS.set(true));
        // A stage in front of the player, who looks along +z.
        command(
            "gamemode survival @a", "effect give @a minecraft:resistance infinite 4 true", "effect give @a minecraft:saturation infinite 1 true",
            "time set noon", "setblock ~x ~y ~z minecraft:air", "tp @a ~x.5 ~y ~z.5 0 10",
            "give @a minecraft:iron_sword[enchantments={\"minecraft:sharpness\":3}]", "give @a minecraft:stone 64", "give @a minecraft:potion[potion_contents=\"minecraft:swiftness\"]",
            "give @a minecraft:shulker_box[container=[{slot:0,item:{id:\"minecraft:diamond\",count:12}},{slot:10,item:{id:\"minecraft:elytra\"}}]]",
            "item replace entity @a armor.head with minecraft:diamond_helmet[damage=300]", "item replace entity @a armor.chest with minecraft:iron_chestplate",
            "item replace entity @a armor.legs with minecraft:golden_leggings[damage=90]", "item replace entity @a armor.feet with minecraft:diamond_boots",
            "item replace entity @a weapon.offhand with minecraft:shield");
        game.waitTicks(20);
        step("notes in the corner", () -> {
            game.runOnClient(mc -> Features.NO_POPUPS.set(false));
            command("recipe take @a *", "recipe give @a minecraft:stick");
            game.waitTicks(20);
            picture("09-hinweis");
        });
        step("standard displays", () -> picture("10-standard"));
        step("all displays", () -> {
            game.runOnClient(mc -> {
                for (HudElement e : Elements.all()) e.set(true);
            });
            command("effect give @a minecraft:speed 90 1", "effect give @a minecraft:poison 8 0");
            input.holdKeyFor(InputConstants.KEY_W, 5);
            picture("11-alle-anzeigen");
        });
        step("server speed", () -> {
            game.waitTicks(60);
            double tps = game.computeOnClient(mc -> Core.tracker().tps(System.currentTimeMillis()));
            yes(tps > 5 && tps <= 20.5, "TPS " + tps);
        });
        step("editor", () -> {
            input.pressKey(InputConstants.KEY_RSHIFT);
            game.waitTicks(3);
            yes(game.computeOnClient(mc -> Editor.isOpen()), "the menu key opens the editor");
            point(20, 8);
            picture("12-editor");
            // Drag the first display into the middle of the window.
            int w = width();
            int h = height();
            var before = game.computeOnClient(mc -> Elements.FPS.box(w, h));
            point(before.x() + 4, before.y() + 4);
            input.holdMouse(InputConstants.MOUSE_BUTTON_LEFT);
            game.waitTicks(2);
            point(before.x() + 104, before.y() + 84);
            input.releaseMouse(InputConstants.MOUSE_BUTTON_LEFT);
            game.waitTicks(3);
            var after = game.computeOnClient(mc -> Elements.FPS.box(w, h));
            // "9" is narrower than "34": the display keeps its middle.
            double wider = Math.abs(after.w() - before.w());
            yes(Math.abs(after.x() - before.x() - 100) < 2 + wider && Math.abs(after.y() - before.y() - 80) < 2, before + " → " + after);
        });
        step("menu", () -> {
            game.runOnClient(mc -> Core.game().show(new Menu()));
            picture("13-menue");
            // Its field for searching takes letters.
            view(360, 180 - 145 + 37, InputConstants.MOUSE_BUTTON_LEFT);
            input.typeChars("zoom");
            picture("14-menue-suche");
            boolean before = game.computeOnClient(mc -> Features.ZOOM.chosen());
            view(200, 100, InputConstants.MOUSE_BUTTON_LEFT);
            yes(game.computeOnClient(mc -> Features.ZOOM.chosen()) != before, "the only card is the zoom");
            for (Menu.Tab tab : Menu.Tab.values()) {
                if (tab == Menu.Tab.MODS) continue;
                game.runOnClient(mc -> {
                    if (tab == Menu.Tab.POINTS) Core.waypoints().add(Core.game(), "Zuhause", x + 12, y, z + 40);
                    Core.game().show(new Menu(tab));
                });
                picture("15-menue-" + tab.name().toLowerCase(java.util.Locale.ROOT));
            }
            game.runOnClient(mc -> Core.game().show(new Menu(Features.CROSSHAIR)));
            picture("16-einstellen");
            game.runOnClient(mc -> Core.config().light(true));
            game.runOnClient(mc -> Core.game().show(new Menu()));
            picture("17-menue-hell");
            game.runOnClient(mc -> Core.config().light(false));
        });
        step("waypoints", () -> {
            look(-17, 0);
            on(Elements.COMPASS);
            picture("18-wegpunkt");
        });
        step("crosshair", () -> {
            on(Features.CROSSHAIR);
            picture("20-fadenkreuz");
        });
        step("zoom", () -> {
            command("setblock ~x ~y~z minecraft:air".replace("~y~z", "~y ~z"));
            on(Features.ZOOM);
            input.holdKey(InputConstants.KEY_C);
            game.waitTicks(15);
            picture("21-zoom");
            input.releaseKey(InputConstants.KEY_C);
        });
        step("freelook", () -> {
            on(Features.FREELOOK);
            float yaw = game.computeOnClient(mc -> mc.player.getYRot());
            input.holdKey(InputConstants.KEY_LALT);
            game.waitTicks(3);
            input.moveCursor(500, -40);
            game.waitTicks(3);
            picture("22-umsehen");
            yes(Math.abs(game.computeOnClient(mc -> mc.player.getYRot()) - yaw) < 0.01, "the figure turned");
            input.releaseKey(InputConstants.KEY_LALT);
        });
        step("brightness", () -> {
            command("time set midnight");
            picture("23-nacht");
            on(Features.FULLBRIGHT);
            picture("24-nacht-hell");
        });
        step("time and sky", () -> {
            on(Features.TIME);
            picture("25-tageszeit");
            game.runOnClient(mc -> Features.SKY.set(true));
            command("time set noon");
            picture("26-himmel");
        });
        step("weather", () -> {
            on(Features.WEATHER);
            game.runOnClient(mc -> Features.WEATHER.kind.set("rain"));
            game.waitTicks(20);
            picture("27-regen");
            yes(!game.computeOnClient(mc -> mc.level.isRaining()), "it only looks like rain");
        });
        step("fog and field of view", () -> {
            on(Features.NO_FOG, Features.FOV);
            picture("28-ohne-nebel");
        });
        step("outline", () -> {
            command("setblock ~x ~y 0 minecraft:air".replace(" 0 ", " " + (z + 3) + " "), "setblock ~x ~y " + (z + 2) + " minecraft:gold_block");
            on(Features.OUTLINE);
            look(0, 25);
            picture("29-umrandung");
            command("setblock ~x ~y " + (z + 2) + " minecraft:air");
        });
        step("hitboxes, health, names, hits", () -> {
            command("summon minecraft:cow ~x.5 ~y " + (z + 2) + ".9 {NoAI:1b}", "summon minecraft:item ~x.5 ~y " + (z + 2) + ".2 {Item:{id:\"minecraft:diamond\",count:5}}");
            on(Features.HITBOXES, Features.HEALTH, Features.ITEM_NAMES, Features.HIT_COLOUR, Elements.CPS, Elements.COMBO);
            game.runOnClient(mc -> Elements.REACH.set(true));
            look(0, 15);
            frame("30-kuh");
            // After a stroke into the air or a window the game ignores the next clicks for ten ticks.
            game.waitTicks(12);
            input.pressMouse(InputConstants.MOUSE_BUTTON_LEFT);
            game.waitTicks(2);
            game.takeScreenshot("31-treffer");
            long now = System.currentTimeMillis();
            yes(game.computeOnClient(mc -> Core.tracker().clicks(true, now)) > 0, "click counted");
            double reach = game.computeOnClient(mc -> Core.tracker().reach(now));
            yes(reach > 0.5 && reach < 4, "reach " + reach);
            yes(game.computeOnClient(mc -> Core.tracker().combo(now)) == 1, "one hit");
            game.runOnClient(mc -> Features.HIT_COLOUR.set(false));
            game.waitTicks(20);
            input.pressMouse(InputConstants.MOUSE_BUTTON_LEFT);
            game.waitTicks(2);
            game.takeScreenshot("32-treffer-normal");
        });
        step("things on the ground", () -> {
            command(
                "summon minecraft:item ~x.2 ~y " + (z + 2) + ".2 {Item:{id:\"minecraft:diamond_sword\"},PickupDelay:32767}",
                "summon minecraft:item ~x.9 ~y " + (z + 2) + ".2 {Item:{id:\"minecraft:stone\",count:40},PickupDelay:32767}",
                "summon minecraft:item ~x.5 ~y " + (z + 3) + ".0 {Item:{id:\"minecraft:apple\",count:20},PickupDelay:32767}");
            look(0, 40);
            game.waitTicks(20);
            picture("33-schwebend");
            on(Features.ITEM_PHYSICS);
            picture("34-liegend");
        });
        step("glint and hand", () -> {
            picture("35-glanz-normal");
            on(Features.GLINT, Features.HAND_ITEM, Features.LOW_SHIELD);
            game.runOnClient(mc -> {
                Features.HAND_ITEM.size.set(150.0);
                Features.HAND_ITEM.up.set(10.0);
            });
            picture("36-glanz-und-hand");
        });
        step("glint goes back", () -> picture("37-glanz-wieder-normal"));
        step("fire", () -> {
            command("effect give @a minecraft:fire_resistance infinite 0 true", "execute at @a run setblock ~ ~ ~ minecraft:fire");
            game.waitTicks(10);
            picture("38-feuer");
            on(Features.LOW_FIRE);
            picture("39-feuer-niedrig");
            command("execute at @a run setblock ~ ~ ~ minecraft:water");
            game.waitTicks(5);
            command("execute at @a run setblock ~ ~ ~ minecraft:air");
        });
        step("from behind", () -> {
            game.runOnClient(mc -> mc.options.setCameraType(CameraType.THIRD_PERSON_FRONT));
            picture("40-figur");
            on(Features.HIDE_ARMOR, Features.NAME_TAGS);
            game.runOnClient(mc -> {
                Features.NAME_TAGS.own.set(true);
                Features.NAME_TAGS.clear.set(true);
            });
            picture("41-ohne-ruestung-mit-namen");
        });
        step("sign by the name", () -> {
            on(Features.NAME_TAGS);
            game.runOnClient(mc -> mc.options.setCameraType(CameraType.THIRD_PERSON_FRONT));
            look(0, 0);
            yes(Features.BADGE.on(), "the sign is there from the start");
            picture("70-zeichen");
            game.runOnClient(mc -> {
                Component name = Component.literal("x");
                yes(Sign.tag(name, mc.player).getString().equals("    x"), "room on the own tag");
                yes(Sign.tag(name, new net.minecraft.world.entity.item.ItemEntity(mc.level, 0, 0, 0, ItemStack.EMPTY)) == name, "only the own tag");
                Features.BADGE.tag.set(false);
                yes(Sign.tag(name, mc.player) == name, "the tag has its own switch");
                yes(listedNow(mc).startsWith("    "), "and the list stays");
                Features.BADGE.tag.set(true);
                Features.BADGE.list.set(false);
                yes(!listedNow(mc).startsWith(" "), "the list has its own switch");
                Features.BADGE.list.set(true);
            });
            input.holdKey(InputConstants.KEY_LSHIFT);
            game.waitTicks(5);
            picture("71-zeichen-geduckt");
            input.releaseKey(InputConstants.KEY_LSHIFT);
            game.waitTicks(5);
            command("time set midnight");
            picture("72-zeichen-nachts");
            command("time set noon");
            // Alone the game shows no list, unless it has points to show.
            command("scoreboard objectives add zeichen dummy", "scoreboard objectives setdisplay list zeichen");
            yes(listed().startsWith("    "), "room in the player list: " + listed());
            input.holdKey(InputConstants.KEY_TAB);
            game.waitTicks(3);
            picture("73-zeichen-liste");
            game.runOnClient(mc -> Features.BADGE.set(false));
            yes(!listed().startsWith(" "), "gone from the player list: " + listed());
            picture("74-ohne-zeichen");
            input.releaseKey(InputConstants.KEY_TAB);
            command("scoreboard objectives remove zeichen");
        });
        step("own cape", () -> {
            game.runOnClient(mc -> mc.options.setCameraType(CameraType.THIRD_PERSON_BACK));
            look(0, 15);
            picture("44-ohne-cape");
            game.runOnClient(mc -> Core.game().show(new Menu(Menu.Tab.CAPES)));
            game.waitTicks(10);
            picture("45-cape-menue");
            // The first card takes it off, then „Streifen“, then „Karo“.
            cape(1);
            picture("46-cape-menue-gewaehlt");
            yes(game.computeOnClient(mc -> Core.launcher().cape() != null && Core.launcher().cape().id().equals("streifen")), "the first own cape");
            game.setScreen(() -> null);
            picture("47-cape-streifen");
            command("item replace entity @a armor.chest with minecraft:elytra");
            picture("48-fluegel-aus-dem-cape");
            game.runOnClient(mc -> Core.launcher().wear("karo"));
            game.waitTicks(10);
            picture("49-fluegel-wie-im-spiel");
            command("item replace entity @a armor.chest with minecraft:iron_chestplate");
            picture("49b-cape-karo");
            game.runOnClient(mc -> Core.game().show(new Menu(Menu.Tab.CAPES)));
            game.waitTicks(10);
            cape(0);
            yes(game.computeOnClient(mc -> Core.launcher().cape() == null), "taken off");
        });
        step("arrow trail", () -> {
            on(Features.ARROW_TRAIL);
            game.runOnClient(mc -> mc.options.setCameraType(CameraType.FIRST_PERSON));
            command("item replace entity @a weapon.mainhand with minecraft:bow", "give @a minecraft:arrow 5");
            look(20, -15);
            input.holdMouseFor(InputConstants.MOUSE_BUTTON_RIGHT, 25);
            // From straight behind all dots lie in one place.
            look(50, -10);
            game.waitTicks(3);
            // „SQ 5 IP 0 T 5“: all of them are the last number.
            int dots = game.computeOnClient(mc -> Integer.parseInt(mc.particleEngine.countParticles().replaceAll(".*\\D", "")));
            game.takeScreenshot("42-pfeilspur");
            yes(dots > 4, dots + " dots behind the arrow");
            game.waitTicks(40);
            command("item replace entity @a weapon.mainhand with minecraft:iron_sword[enchantments={\"minecraft:sharpness\":3}]");
        });
        step("tnt", () -> {
            on(Features.TNT_TIME, Features.PARTICLES);
            command("summon minecraft:tnt ~x.5 ~y " + (z + 5) + ".5 {fuse:400}");
            picture("43-tnt");
        });
        parts();
        windows();
        keys();
        people();
        step("death", () -> {
            game.runOnClient(mc -> Features.WAYPOINTS.death.set(true));
            int before = game.computeOnClient(mc -> Core.waypoints().ofWorld(Core.game()).size());
            command("kill @a");
            game.waitTicks(10);
            picture("80-tod");
            yes(game.computeOnClient(mc -> Core.waypoints().ofWorld(Core.game()).size()) == before + 1, "the place is remembered");
            game.runOnClient(mc -> mc.player.respawn());
            game.waitTicks(20);
        });
        step("pause", () -> {
            game.setScreen(() -> new PauseScreen(true));
            picture("81-pause");
        });
        step("borderless", () -> {
            game.runOnClient(mc -> mc.getWindow().toggleFullScreen());
            game.waitTicks(10);
            LOG.info("== full screen of the game: {}", window());
            on(Features.BORDERLESS);
            game.waitTicks(10);
            LOG.info("== borderless: {}", window());
            yes(window().startsWith("no monitor, no frame"), "borderless: " + window());
            game.runOnClient(mc -> mc.getWindow().toggleFullScreen());
            game.waitTicks(10);
            yes(window().startsWith("no monitor, frame"), "a window again: " + window());
            LOG.info("== window again: {}", window());
        });
        step("clean picture", () -> {
            game.runOnClient(mc -> Core.game().cleanShot());
            game.waitTicks(10);
            long pictures = game.computeOnClient(mc -> {
                String[] there = mc.gameDirectory.toPath().resolve("screenshots").toFile().list((d, n) -> n.matches("\\d{4}-.*\\.png"));
                return there == null ? 0L : there.length;
            });
            yes(pictures > 0, "no picture was saved");
        });
    }

    private String window() {
        return game.computeOnClient(mc -> {
            long at = mc.getWindow().handle();
            return (GLFW.glfwGetWindowMonitor(at) == 0 ? "no monitor" : "monitor") + (GLFW.glfwGetWindowAttrib(at, GLFW.GLFW_DECORATED) == 0 ? ", no frame" : ", frame")
                + ", " + mc.getWindow().getX() + "/" + mc.getWindow().getY() + ", " + mc.getWindow().getScreenWidth() + " x " + mc.getWindow().getScreenHeight();
        });
    }

    /** What Minecraft shows itself, moved and made smaller. */
    private void parts() {
        step("parts of the game", () -> {
            command(
                "bossbar add test:one \"Drache\"", "bossbar set test:one players @a", "bossbar set test:one value 60",
                "scoreboard objectives add punkte dummy \"Punkte\"", "scoreboard objectives setdisplay sidebar punkte",
                "scoreboard players set Anna punkte 12", "scoreboard players set Ben punkte 7",
                "title @a times 0 200 0", "title @a subtitle \"Untertitel\"", "title @a title \"Titel\"",
                "tellraw @a \"Eine Zeile im Chat\"", "tellraw @a \"Noch eine Zeile\"");
            command("title @a actionbar \"Aktionsleiste\"");
            picture("50-spielteile");
            on(Features.BOSS_BAR, Features.SCOREBOARD, Features.TITLE, Features.ACTION_BAR, Features.CHAT, Features.HOTBAR, Features.EFFECT_ICONS);
            int w = width();
            int h = height();
            game.runOnClient(mc -> {
                Features.BOSS_BAR.moveTo(4, 60, w, h);
                Features.SCOREBOARD.numbers.set(false);
                Features.SCOREBOARD.resize(130);
                Features.TITLE.resize(50);
                Features.ACTION_BAR.moveTo(20, 100, w, h);
                Features.CHAT.moveTo(w - 200, 20, w, h);
                Features.CHAT.time.set(true);
                Features.CHAT.clear.set(true);
                Features.HOTBAR.resize(80);
            });
            command("tellraw @a \"Mit Uhrzeit\"", "title @a actionbar \"Aktionsleiste\"");
            picture("51-spielteile-verschoben");
        });
        step("soft hotbar, chat and list", () -> {
            command("scoreboard objectives setdisplay list punkte");
            slow(true);
            game.runOnClient(mc -> mc.player.getInventory().setSelectedSlot(0));
            slow(false);
            game.waitTicks(40);
            slow(true);
            game.runOnClient(mc -> mc.player.getInventory().setSelectedSlot(8));
            command("tellraw @a \"Diese Zeile schiebt sich herein\"");
            input.holdKey(InputConstants.KEY_TAB);
            game.waitTicks(3);
            game.takeScreenshot("54-weich-unterwegs");
            yes(game.computeOnClient(mc -> Features.SMOOTH.chat(System.nanoTime())) > 0, "the chat does not move");
            slow(false);
            until(() -> game.computeOnClient(mc -> Features.SMOOTH.chat(System.nanoTime())) == 0, "the chat never arrives");
            game.waitTicks(40);
            picture("55-weich-fertig");
            input.releaseKey(InputConstants.KEY_TAB);
            game.runOnClient(mc -> mc.player.getInventory().setSelectedSlot(0));
        });
        step("player list", () -> {
            command("scoreboard objectives setdisplay list punkte");
            input.holdKey(InputConstants.KEY_TAB);
            game.waitTicks(3);
            picture("52-tabliste");
            on(Features.TAB_LIST);
            game.runOnClient(mc -> Features.TAB_LIST.resize(150));
            picture("53-tabliste-gross");
            input.releaseKey(InputConstants.KEY_TAB);
        });
        step("streamer", () -> {
            on(Features.STREAMER);
            String name = game.computeOnClient(mc -> mc.getUser().getName());
            command(
                "tellraw @a [{\"text\":\"Hallo \"},{\"selector\":\"@p\"}]",
                "bossbar set test:one name \"Boss von " + name + "\"",
                "title @a subtitle \"für " + name.toUpperCase(java.util.Locale.ROOT) + "\"", "title @a title \"" + name + "\"",
                "title @a actionbar \"" + name + " auf der Leiste\"");
            input.holdKey(InputConstants.KEY_TAB);
            picture("54-streamer");
            input.releaseKey(InputConstants.KEY_TAB);
            yes(game.computeOnClient(mc -> {
                MutableComponent letters = Component.literal("<");
                ChatFormatting[] colours = {ChatFormatting.RED, ChatFormatting.GOLD};
                for (int i = 0; i < name.length(); i++) letters.append(Component.literal(name.substring(i, i + 1)).withStyle(colours[i % 2]));
                letters.append(">");
                StringBuilder seen = new StringBuilder();
                Names.clean(letters.getVisualOrderText()).accept((at, style, c) -> {
                    seen.appendCodePoint(c);
                    return true;
                });
                return Names.clean(letters).getString().equals("<Streamer>") && seen.toString().equals("<Streamer>")
                    && Names.clean(Component.literal("nichts")).getString().equals("nichts");
            }), "a name in many colours");
            yes(game.computeOnClient(Minecraft::showOnlyReducedInfo), "no coordinates with F3");
            input.pressKey(InputConstants.KEY_F3);
            picture("54b-streamer-f3");
            yes(game.computeOnClient(mc -> !mc.debugEntries.getCurrentlyEnabled().contains(DebugScreenEntries.PLAYER_POSITION)), "the place is not in the list");
            game.runOnClient(mc -> Features.STREAMER.set(false));
            game.waitTicks(2);
            yes(game.computeOnClient(mc -> mc.debugEntries.getCurrentlyEnabled().contains(DebugScreenEntries.PLAYER_POSITION)), "and is there again");
            input.pressKey(InputConstants.KEY_F3);
            command("bossbar remove test:one", "scoreboard objectives remove punkte", "title @a clear");
        });
        step("sprint with toggle in the options", () -> {
            game.runOnClient(mc -> mc.options.toggleSprint().set(true));
            on(Features.SPRINT);
            for (int i = 0; i < 5; i++) {
                game.waitTicks(1);
                yes(game.computeOnClient(mc -> mc.options.keySprint.isDown()), "runs all the time");
            }
            game.runOnClient(mc -> Features.SPRINT.set(false));
            game.waitTicks(2);
            yes(!game.computeOnClient(mc -> mc.options.keySprint.isDown()), "and ends");
            game.runOnClient(mc -> mc.options.toggleSprint().set(false));
        });
    }

    private void windows() {
        step("inventory", () -> {
            game.setScreen(() -> new InventoryScreen(Minecraft.getInstance().player));
            picture("60-inventar");
            yes(screen(s -> s.children().stream().anyMatch(net.minecraft.client.gui.components.EditBox.class::isInstance)), "no field to search");
            double[] field = game.computeOnClient(mc -> {
                for (GuiEventListener one : mc.screen.children()) {
                    if (one instanceof net.minecraft.client.gui.components.EditBox b) return new double[] {b.getX() + 10, b.getY() + 6};
                }
                throw new AssertionError();
            });
            click(field[0], field[1], InputConstants.MOUSE_BUTTON_LEFT);
            input.typeChars("stein");
            // An „e“ in the field must not close the window.
            yes(screen(InventoryScreen.class::isInstance), "still open");
            picture("61-inventar-suche");
        });
        step("soft windows", () -> {
            slow(true);
            game.setScreen(() -> new InventoryScreen(Minecraft.getInstance().player));
            game.waitTicks(1);
            game.takeScreenshot("67-weich-inventar");
            yes(opens() < 1, "the window is there at once");
            slow(false);
            until(() -> opens() == 1, "the window never opens");
            picture("68-weich-inventar-fertig");
        });
        step("shulker", () -> {
            on(Features.SHINY_POTIONS);
            game.setScreen(() -> new InventoryScreen(Minecraft.getInstance().player));
            game.waitTicks(3);
            double[] at = hotbar(3);
            point(at[0], at[1]);
            picture("62-shulker");
        });
        step("locked place", () -> {
            on(Features.SLOT_LOCK);
            game.setScreen(() -> new InventoryScreen(Minecraft.getInstance().player));
            game.waitTicks(3);
            double[] at = hotbar(1);
            point(at[0], at[1]);
            input.pressKey(InputConstants.KEY_L);
            game.waitTicks(3);
            yes(game.computeOnClient(mc -> Features.SLOT_LOCK.holds(1)), "locked");
            input.pressMouse(InputConstants.MOUSE_BUTTON_LEFT);
            input.pressKey(InputConstants.KEY_Q);
            game.waitTicks(5);
            picture("63-gesperrt");
            yes(count(1) == 64, "it stays: " + count(1));
            game.setScreen(() -> null);
            game.runOnClient(mc -> mc.player.getInventory().setSelectedSlot(1));
            input.pressKey(InputConstants.KEY_Q);
            game.waitTicks(5);
            yes(count(1) == 64, "nothing thrown away: " + count(1));
        });
        step("sizes and clear ground", () -> {
            on(Features.MENU_SIZE, Features.CLEAR_WINDOWS);
            game.runOnClient(mc -> {
                Features.MENU_SIZE.inventory.set(2.0);
                Features.MENU_SIZE.menus.set(1.0);
            });
            game.setScreen(() -> new InventoryScreen(Minecraft.getInstance().player));
            picture("64-inventar-klein");
            game.setScreen(() -> new PauseScreen(true));
            picture("65-pause-klein");
            game.setScreen(() -> null);
            picture("66-wieder-normal");
        });
    }

    /** The soft movements so slow that a picture catches them. */
    private void slow(boolean slow) {
        game.runOnClient(mc -> Features.SMOOTH.pace = slow ? 0.02 : 1);
    }

    private float opens() {
        return game.computeOnClient(mc -> Features.SMOOTH.window(System.nanoTime()));
    }

    private void until(java.util.function.BooleanSupplier done, String what) {
        for (int i = 0; i < 400; i++) {
            if (done.getAsBoolean()) return;
            game.waitTicks(1);
        }
        throw new AssertionError(what);
    }

    /** A card on the page with the capes. */
    private void cape(int number) {
        // The menu is 520 × 290 of our units in the middle of 640 × 360.
        view((640 - 520) / 2 + 8 + 31 + 67 * number, (360 - 290) / 2 + 60 + 40, InputConstants.MOUSE_BUTTON_LEFT);
        game.waitTicks(10);
    }

    /** The middle of a place of the hotbar in the open inventory: a window of 176 × 166 in the middle. */
    private double[] hotbar(int number) {
        return game.computeOnClient(mc -> new double[] {(mc.screen.width - 176) / 2 + 16 + 18 * number, (mc.screen.height - 166) / 2 + 150});
    }

    private int count(int slot) {
        return game.computeOnClient(mc -> {
            ItemStack stack = mc.player.getInventory().getItem(slot);
            return stack.getCount();
        });
    }

    private void keys() {
        step("drop the stack", () -> {
            on(Features.DROP_STACK);
            game.runOnClient(mc -> mc.player.getInventory().setSelectedSlot(1));
            look(0, -20);
            input.pressKey(InputConstants.KEY_Q);
            game.waitTicks(5);
            yes(count(1) == 0, "the whole stack: " + count(1));
            game.runOnClient(mc -> mc.player.getInventory().setSelectedSlot(0));
        });
        step("sprint", () -> {
            on(Features.SPRINT);
            input.holdKey(InputConstants.KEY_W);
            game.waitTicks(10);
            boolean sprints = game.computeOnClient(mc -> mc.player.isSprinting());
            input.releaseKey(InputConstants.KEY_W);
            yes(sprints, "walks instead of running");
        });
        step("text on a key", () -> {
            on(Features.AUTO_TEXT);
            game.runOnClient(mc -> {
                Features.AUTO_TEXT.texts.get(0).set("Guten Tag");
                Features.AUTO_TEXT.keys.get(0).set((int) 'J');
            });
            input.pressKey(InputConstants.KEY_J);
            game.waitTicks(10);
            picture("67-autotext");
        });
        step("waypoint with a key", () -> {
            int before = game.computeOnClient(mc -> Core.waypoints().ofWorld(Core.game()).size());
            input.pressKey(InputConstants.KEY_B);
            game.waitTicks(5);
            yes(game.computeOnClient(mc -> Core.waypoints().ofWorld(Core.game()).size()) == before + 1, "one more");
        });
    }

    private void people() {
        step("player menu", () -> {
            command("tellraw @a [{\"text\":\"Hier ist \"},{\"selector\":\"@p\"}]");
            game.setScreen(() -> new net.minecraft.client.gui.screens.ChatScreen("", false));
            game.waitTicks(3);
            picture("70-chat");
            // The name in the last line, right after „Hier ist “.
            click(4 + 60, height() - 40 - 5, InputConstants.MOUSE_BUTTON_RIGHT);
            picture("71-spieler-menue");
            yes(!screen(net.minecraft.client.gui.screens.ChatScreen.class::isInstance), "a right click on a name opens the menu");
        });
    }
}
