package eu.darkbot.mod.test;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import eu.darkbot.mod.link.Launcher;
import java.awt.image.BufferedImage;
import java.io.BufferedReader;
import java.io.File;
import java.io.IOException;
import java.io.InputStreamReader;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import javax.imageio.ImageIO;
import net.fabricmc.loader.api.entrypoint.PreLaunchEntrypoint;

/** Plays the launcher at the other end of the line: two accounts, nothing of them is real, and two capes. */
public final class FakeLauncher implements PreLaunchEntrypoint {
    static final String ONE = "DB_Tester";
    static final String TWO = "DB_Zweiter";
    private static final String[] IDS = {"00000000000040008000000000000001", "00000000000040008000000000000002"};

    @Override
    public void onPreLaunch() {
        String given = System.getenv(Launcher.VARIABLE);
        if (given == null) return;
        int port = Integer.parseInt(given.substring(0, given.indexOf(':')));
        String key = given.substring(given.indexOf(':') + 1);
        try {
            ServerSocket server = new ServerSocket(port, 1, InetAddress.getLoopbackAddress());
            Thread t = new Thread(() -> serve(server, key), "fake launcher");
            t.setDaemon(true);
            t.start();
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    private static void serve(ServerSocket server, String key) {
        try (Socket game = server.accept()) {
            BufferedReader in = new BufferedReader(new InputStreamReader(game.getInputStream(), StandardCharsets.UTF_8));
            for (String line = in.readLine(); line != null; line = in.readLine()) {
                JsonObject o = JsonParser.parseString(line).getAsJsonObject();
                String answer = switch (o.get("ask").getAsString()) {
                    case "hello" -> key.equals(o.get("key").getAsString()) ? list() : null;
                    case "accounts" -> list();
                    case "capes" -> "\"ok\":{\"capes\":[" + cape("streifen") + "," + cape("karo") + "]}";
                    case "cape" -> {
                        String wanted = o.get("cape").getAsString();
                        String told = "{\"tell\":\"cape\",\"cape\":" + (wanted.isEmpty() ? "null" : cape(wanted)) + "}\n";
                        game.getOutputStream().write(told.getBytes(StandardCharsets.UTF_8));
                        yield "\"ok\":{}";
                    }
                    case "session" -> session(o.get("account").getAsString());
                    default -> "\"ok\":{}";
                };
                if (answer == null) return;
                game.getOutputStream().write(("{\"id\":" + o.get("id").getAsInt() + "," + answer + "}\n").getBytes(StandardCharsets.UTF_8));
            }
        } catch (IOException e) {
            System.out.println("fake launcher: " + e);
        }
    }

    /** „streifen“: 64 × 32 with wings; „karo“: 256 × 128, with nothing where the wings are. */
    private static String cape(String id) throws IOException {
        File file = new File("fake-" + id + ".png").getAbsoluteFile();
        if (!file.exists()) {
            boolean small = id.equals("streifen");
            int s = small ? 1 : 4;
            BufferedImage image = new BufferedImage(64 * s, 32 * s, BufferedImage.TYPE_INT_ARGB);
            for (int y = 0; y < (small ? 22 : 17) * s; y++) {
                for (int x = 0; x < (small ? 46 : 22) * s; x++) {
                    boolean red = small ? y / 2 % 2 == 0 : (x / 6 + y / 6) % 2 == 0;
                    image.setRGB(x, y, red ? 0xFFFF2D46 : 0xFF140A0E);
                }
            }
            ImageIO.write(image, "png", file);
        }
        String path = file.getPath().replace("\\", "\\\\");
        return "{\"id\":\"" + id + "\",\"name\":\"" + (id.equals("karo") ? "Karo" : "Streifen") + "\",\"file\":\"" + path + "\"}";
    }

    private static String list() {
        return "\"ok\":{\"accounts\":[" + account(0, ONE) + "," + account(1, TWO) + "," + account(1, "DB_Abgemeldet").replace("\"id\":\"1\"", "\"id\":\"2\"").replace(IDS[1], IDS[1].replace('2', '3')) + "]}";
    }

    private static String account(int n, String name) {
        return "{\"id\":\"" + n + "\",\"name\":\"" + name + "\",\"uuid\":\"" + IDS[n] + "\",\"active\":" + (n == 0) + "}";
    }

    private static String session(String id) {
        if (id.equals("2")) return "\"error\":{\"code\":\"LOGIN_NEEDED\",\"text\":\"\"}";
        int n = Integer.parseInt(id);
        return "\"ok\":{\"name\":\"" + (n == 0 ? ONE : TWO) + "\",\"uuid\":\"" + IDS[n] + "\",\"token\":\"not-a-real-token-" + n + "\",\"xuid\":\"1\",\"clientId\":\"2\"}";
    }
}
