package gg.viento.hud;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonObject;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import net.fabricmc.loader.api.FabricLoader;

/** Saves module on/off state and positions to config/viento-hud.json. */
public final class Config {
    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

    private Config() {
    }

    private static Path file() {
        return FabricLoader.getInstance().getConfigDir().resolve("viento-hud.json");
    }

    /** The launcher writes {"mode":"light"|"normal"} to config/viento-hud-launcher.json. */
    public static void loadLauncherMode() {
        try {
            Path p = FabricLoader.getInstance().getConfigDir().resolve("viento-hud-launcher.json");
            if (!Files.exists(p)) return;
            JsonObject o = GSON.fromJson(Files.readString(p, StandardCharsets.UTF_8), JsonObject.class);
            Modules.lightMode = o.has("mode") && "light".equals(o.get("mode").getAsString());
        } catch (Exception e) {
            VientoHud.LOG.warn("Could not read viento-hud-launcher.json", e);
        }
    }

    public static void load() {
        try {
            if (!Files.exists(file())) return;
            JsonObject root = GSON.fromJson(Files.readString(file(), StandardCharsets.UTF_8), JsonObject.class);
            if (root.has("_menu")) gg.viento.hud.screen.MenuStyle.read(root.getAsJsonObject("_menu"));
            for (HudModule m : Modules.ALL) {
                if (!root.has(m.id)) continue;
                JsonObject o = root.getAsJsonObject(m.id);
                if (o.has("enabled")) m.enabled = o.get("enabled").getAsBoolean();
                if (o.has("x")) m.x = o.get("x").getAsInt();
                if (o.has("y")) m.y = o.get("y").getAsInt();
                if (o.has("color")) m.color = o.get("color").getAsInt();
                if (o.has("background")) m.background = o.get("background").getAsBoolean();
                if (o.has("shadow")) m.shadow = o.get("shadow").getAsBoolean();
                if (o.has("brackets")) m.brackets = o.get("brackets").getAsBoolean();
                if (o.has("chroma")) m.chroma = o.get("chroma").getAsBoolean();
                if (o.has("zone") && m.zone != null) m.zone = o.get("zone").getAsString();
                if (o.has("scale")) m.scale = Math.max(0.5f, Math.min(2f, o.get("scale").getAsFloat()));
            }
        } catch (Exception e) {
            VientoHud.LOG.warn("Could not read viento-hud.json, using defaults", e);
        }
    }

    public static void save() {
        JsonObject root = new JsonObject();
        for (HudModule m : Modules.ALL) {
            JsonObject o = new JsonObject();
            o.addProperty("enabled", m.enabled);
            o.addProperty("x", m.x);
            o.addProperty("y", m.y);
            o.addProperty("color", m.color);
            o.addProperty("background", m.background);
            o.addProperty("shadow", m.shadow);
            o.addProperty("brackets", m.brackets);
            o.addProperty("chroma", m.chroma);
            o.addProperty("scale", m.scale);
            if (m.zone != null) o.addProperty("zone", m.zone);
            root.add(m.id, o);
        }
        root.add("_menu", gg.viento.hud.screen.MenuStyle.write());
        try {
            Files.writeString(file(), GSON.toJson(root), StandardCharsets.UTF_8);
        } catch (IOException e) {
            VientoHud.LOG.warn("Could not save viento-hud.json", e);
        }
    }
}
