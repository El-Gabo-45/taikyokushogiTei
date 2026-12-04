package com.elgabo45.taikyokushogi;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Board, piece and page palettes.
 *
 * This is a direct port of {@code web/src/game/themes.ts}: the same built-in
 * themes, colour keys, board styles and piece styles. Keeping the table in one
 * place means the native board can reproduce the web renderer without a
 * WebView or a second hand-maintained colour list.
 */
final class BoardTheme {
    static final int BOARD_CLASSIC = 0;
    static final int BOARD_PLAIN = 1;
    static final int BOARD_CONTRAST = 2;

    static final int PIECE_CLASSIC = 0;
    static final int PIECE_FLAT = 1;
    static final int PIECE_OUTLINE = 2;

    private static final String[] COLOR_KEYS = {
        "boardLight", "boardDark", "grid", "bg", "pieceLight", "pieceDark",
        "pieceInk", "promotedInk", "pieceBorder", "coord", "select",
        "legalEmpty", "legalCapture", "lastMove", "hover", "inspect"
    };

    private static final Map<String, Integer> BASE_COLORS = new LinkedHashMap<>();
    private static final List<BoardTheme> BUILTIN = new ArrayList<>();

    static {
        BASE_COLORS.put("boardLight", parseColor("#d8b87a"));
        BASE_COLORS.put("boardDark", parseColor("#d1ae6d"));
        BASE_COLORS.put("grid", parseColor("rgba(0, 0, 0, 0.65)"));
        BASE_COLORS.put("bg", parseColor("#0a0a1a"));
        BASE_COLORS.put("pieceLight", parseColor("#ddd190"));
        BASE_COLORS.put("pieceDark", parseColor("#d3ae5f"));
        BASE_COLORS.put("pieceInk", parseColor("#000000"));
        BASE_COLORS.put("promotedInk", parseColor("#b40100"));
        BASE_COLORS.put("pieceBorder", parseColor("#000000"));
        BASE_COLORS.put("coord", parseColor("#888888"));
        BASE_COLORS.put("select", parseColor("#ffd700"));
        BASE_COLORS.put("legalEmpty", parseColor("rgba(92, 184, 92, 0.55)"));
        BASE_COLORS.put("legalCapture", parseColor("rgba(217, 83, 79, 0.55)"));
        BASE_COLORS.put("lastMove", parseColor("rgba(74, 144, 217, 0.45)"));
        BASE_COLORS.put("hover", parseColor("rgba(255, 215, 0, 0.20)"));
        BASE_COLORS.put("inspect", parseColor("#4ad9d9"));

        add("auto", "Auto", "auto", new String[] {});
        add("dark", "Dark", "dark", new String[] {});
        add("light", "Light", "light", new String[] {
            "bg", "#e8eaf0",
            "grid", "rgba(0, 0, 0, 0.35)",
            "coord", "#5a6070"
        });
        add("parchment", "Parchment", "parchment", new String[] {
            "boardLight", "#efe9d8",
            "boardDark", "#d2c7a8",
            "bg", "#e6dfcc",
            "grid", "rgba(60, 50, 30, 0.45)",
            "pieceLight", "#efe5bd",
            "pieceDark", "#d9c894",
            "coord", "#6a6356",
            "select", "#c47a2c"
        });
        add("midnight", "Midnight", "midnight", new String[] {
            "boardLight", "#34426b",
            "boardDark", "#283556",
            "grid", "rgba(0, 0, 0, 0.5)",
            "bg", "#0b1020",
            "pieceLight", "#d5dced",
            "pieceDark", "#9aa8c8",
            "pieceInk", "#111a30",
            "promotedInk", "#ff6b6b",
            "pieceBorder", "#0b1020",
            "coord", "#8a99bd",
            "select", "#ffd166",
            "legalEmpty", "rgba(72, 219, 181, 0.5)",
            "legalCapture", "rgba(255, 107, 107, 0.5)",
            "lastMove", "rgba(102, 169, 255, 0.45)",
            "hover", "rgba(255, 209, 102, 0.20)",
            "inspect", "#48dbfb"
        });
        add("forest", "Forest", "forest", new String[] {
            "boardLight", "#d3ddb0",
            "boardDark", "#b9ca98",
            "grid", "rgba(20, 40, 20, 0.5)",
            "bg", "#101c14",
            "pieceLight", "#ece5bd",
            "pieceDark", "#cfc79c",
            "pieceInk", "#1a2b1c",
            "promotedInk", "#b3402f",
            "pieceBorder", "#243b26",
            "coord", "#8ba482",
            "select", "#f2c14e",
            "legalEmpty", "rgba(80, 190, 110, 0.5)",
            "legalCapture", "rgba(220, 90, 70, 0.5)",
            "lastMove", "rgba(120, 190, 230, 0.45)",
            "hover", "rgba(242, 193, 78, 0.2)",
            "inspect", "#7ee081"
        });
        add("crimson", "Crimson", "crimson", new String[] {
            "boardLight", "#e9cbb2",
            "boardDark", "#d6ae91",
            "grid", "rgba(50, 20, 20, 0.5)",
            "bg", "#23131a",
            "pieceLight", "#f2dec0",
            "pieceDark", "#d9bfa1",
            "pieceInk", "#32171c",
            "promotedInk", "#a3122c",
            "pieceBorder", "#3a1e24",
            "coord", "#a88b83",
            "select", "#ffd166",
            "legalEmpty", "rgba(90, 180, 110, 0.5)",
            "legalCapture", "rgba(255, 110, 90, 0.5)",
            "lastMove", "rgba(120, 170, 230, 0.45)",
            "hover", "rgba(255, 209, 102, 0.2)",
            "inspect", "#ff9f68"
        });
        add("solar", "Solar", "solar", new String[] {
            "boardLight", "#f6e3b4",
            "boardDark", "#e6cb92",
            "bg", "#fdf3dc",
            "grid", "rgba(90, 60, 20, 0.45)",
            "pieceLight", "#fff4cf",
            "pieceDark", "#ecd9a4",
            "pieceInk", "#4a3510",
            "promotedInk", "#c0431a",
            "pieceBorder", "#7a5a24",
            "coord", "#7a6640",
            "select", "#c47a2c",
            "legalEmpty", "rgba(70, 160, 100, 0.5)",
            "legalCapture", "rgba(210, 80, 60, 0.5)",
            "lastMove", "rgba(90, 150, 210, 0.45)",
            "hover", "rgba(196, 122, 44, 0.2)",
            "inspect", "#3a8fb7"
        });
    }

    /**
     * CSS colour keywords accepted by the web theme schema. The web allows
     * named colours such as {@code black} or {@code whitesmoke}; without this
     * table an imported theme would paint those keys opaque black.
     */
    private static final Map<String, Integer> CSS_COLORS = new HashMap<>();

    static {
        String table =
            "aliceblue:f0f8ff,antiquewhite:faebd7,aqua:00ffff,aquamarine:7fffd4,"
            + "azure:f0ffff,beige:f5f5dc,bisque:ffe4c4,black:000000,"
            + "blanchedalmond:ffebcd,blue:0000ff,blueviolet:8a2be2,brown:a52a2a,"
            + "burlywood:deb887,cadetblue:5f9ea0,chartreuse:7fff00,chocolate:d2691e,"
            + "coral:ff7f50,cornflowerblue:6495ed,cornsilk:fff8dc,crimson:dc143c,"
            + "cyan:00ffff,darkblue:00008b,darkcyan:008b8b,darkgoldenrod:b8860b,"
            + "darkgray:a9a9a9,darkgreen:006400,darkgrey:a9a9a9,darkkhaki:bdb76b,"
            + "darkmagenta:8b008b,darkolivegreen:556b2f,darkorange:ff8c00,"
            + "darkorchid:9932cc,darkred:8b0000,darksalmon:e9967a,"
            + "darkseagreen:8fbc8f,darkslateblue:483d8b,darkslategray:2f4f4f,"
            + "darkslategrey:2f4f4f,darkturquoise:00ced1,darkviolet:9400d3,"
            + "deeppink:ff1493,deepskyblue:00bfff,dimgray:696969,dimgrey:696969,"
            + "dodgerblue:1e90ff,firebrick:b22222,floralwhite:fffaf0,"
            + "forestgreen:228b22,fuchsia:ff00ff,gainsboro:dcdcdc,"
            + "ghostwhite:f8f8ff,gold:ffd700,goldenrod:daa520,gray:808080,"
            + "green:008000,greenyellow:adff2f,grey:808080,honeydew:f0fff0,"
            + "hotpink:ff69b4,indianred:cd5c5c,indigo:4b0082,ivory:fffff0,"
            + "khaki:f0e68c,lavender:e6e6fa,lavenderblush:fff0f5,"
            + "lawngreen:7cfc00,lemonchiffon:fffacd,lightblue:add8e6,"
            + "lightcoral:f08080,lightcyan:e0ffff,"
            + "lightgoldenrodyellow:fafad2,lightgray:d3d3d3,lightgreen:90ee90,"
            + "lightgrey:d3d3d3,lightpink:ffb6c1,lightsalmon:ffa07a,"
            + "lightseagreen:20b2aa,lightskyblue:87cefa,lightslategray:778899,"
            + "lightslategrey:778899,lightsteelblue:b0c4de,lightyellow:ffffe0,"
            + "lime:00ff00,limegreen:32cd32,linen:faf0e6,magenta:ff00ff,"
            + "maroon:800000,mediumaquamarine:66cdaa,mediumblue:0000cd,"
            + "mediumorchid:ba55d3,mediumpurple:9370db,mediumseagreen:3cb371,"
            + "mediumslateblue:7b68ee,mediumspringgreen:00fa9a,"
            + "mediumturquoise:48d1cc,mediumvioletred:c71585,"
            + "midnightblue:191970,mintcream:f5fffa,mistyrose:ffe4e1,"
            + "moccasin:ffe4b5,navajowhite:ffdead,navy:000080,oldlace:fdf5e6,"
            + "olive:808000,olivedrab:6b8e23,orange:ffa500,orangered:ff4500,"
            + "orchid:da70d6,palegoldenrod:eee8aa,palegreen:98fb98,"
            + "paleturquoise:afeeee,palevioletred:db7093,papayawhip:ffefd5,"
            + "peachpuff:ffdab9,peru:cd853f,pink:ffc0cb,plum:dda0dd,"
            + "powderblue:b0e0e6,purple:800080,rebeccapurple:663399,red:ff0000,"
            + "rosybrown:bc8f8f,royalblue:4169e1,saddlebrown:8b4513,"
            + "salmon:fa8072,sandybrown:f4a460,seagreen:2e8b57,seashell:fff5ee,"
            + "sienna:a0522d,silver:c0c0c0,skyblue:87ceeb,slateblue:6a5acd,"
            + "slategray:708090,slategrey:708090,snow:fffafa,"
            + "springgreen:00ff7f,steelblue:4682b4,tan:d2b48c,teal:008080,"
            + "thistle:d8bfd8,tomato:ff6347,turquoise:40e0d0,violet:ee82ee,"
            + "wheat:f5deb3,white:ffffff,whitesmoke:f5f5f5,yellow:ffff00,"
            + "yellowgreen:9acd32";
        for (String entry : table.split(",")) {
            int colon = entry.indexOf(':');
            CSS_COLORS.put(
                entry.substring(0, colon),
                0xFF000000 | Integer.parseInt(entry.substring(colon + 1), 16)
            );
        }
        CSS_COLORS.put("transparent", 0x00000000);
    }

    final String id;
    final String name;
    final String scheme;
    final int boardStyle;
    final int pieceStyle;
    private final Map<String, Integer> colors;

    private BoardTheme(
        String id,
        String name,
        String scheme,
        int boardStyle,
        int pieceStyle,
        Map<String, Integer> colors
    ) {
        this.id = id;
        this.name = name;
        this.scheme = scheme;
        this.boardStyle = boardStyle;
        this.pieceStyle = pieceStyle;
        this.colors = colors;
    }

    private static void add(
        String id,
        String name,
        String scheme,
        String[] overrides
    ) {
        Map<String, Integer> colors = new LinkedHashMap<>(BASE_COLORS);
        for (int i = 0; i + 1 < overrides.length; i += 2) {
            colors.put(overrides[i], parseColor(overrides[i + 1]));
        }
        BUILTIN.add(new BoardTheme(
            id,
            name,
            scheme,
            BOARD_CLASSIC,
            PIECE_CLASSIC,
            Collections.unmodifiableMap(colors)
        ));
    }

    int color(String key) {
        Integer value = colors.get(key);
        return value == null ? 0xFF000000 : value;
    }

    BoardTheme withStyles(int board, int piece) {
        return new BoardTheme(id, name, scheme, board, piece, colors);
    }

    BoardTheme renamed(String newId, String newName) {
        return new BoardTheme(newId, newName, scheme, boardStyle, pieceStyle, colors);
    }

    BoardTheme withColor(String key, int color) {
        Map<String, Integer> next = new LinkedHashMap<>(colors);
        next.put(key, color);
        return new BoardTheme(id, name, scheme, boardStyle, pieceStyle, next);
    }

    static List<BoardTheme> builtins() {
        return Collections.unmodifiableList(BUILTIN);
    }

    static BoardTheme template() {
        return resolve("parchment").renamed("my-theme", "My theme");
    }

    static BoardTheme resolve(String id) {
        for (BoardTheme theme : BUILTIN) {
            if (theme.id.equals(id)) return theme;
        }
        BoardTheme fallback = BUILTIN.get(0);
        return fallback;
    }

    static boolean isBuiltin(String id) {
        for (BoardTheme theme : BUILTIN) {
            if (theme.id.equals(id)) return true;
        }
        return false;
    }

    static String[] colorKeys() {
        return COLOR_KEYS.clone();
    }

    Map<String, Integer> colors() {
        return Collections.unmodifiableMap(colors);
    }

    static String boardStyleId(int style) {
        if (style == BOARD_PLAIN) return "plain";
        if (style == BOARD_CONTRAST) return "contrast";
        return "classic";
    }

    static String pieceStyleId(int style) {
        if (style == PIECE_FLAT) return "flat";
        if (style == PIECE_OUTLINE) return "outline";
        return "classic";
    }

    static int parseBoardStyle(String value) {
        if ("plain".equals(value)) return BOARD_PLAIN;
        if ("contrast".equals(value)) return BOARD_CONTRAST;
        return BOARD_CLASSIC;
    }

    static int parsePieceStyle(String value) {
        if ("flat".equals(value)) return PIECE_FLAT;
        if ("outline".equals(value)) return PIECE_OUTLINE;
        return PIECE_CLASSIC;
    }

    /** Pretty JSON matching the web theme-file schema. */
    String toJson() {
        try {
            JSONObject root = new JSONObject();
            root.put("id", id);
            root.put("name", name);
            root.put("scheme", scheme);
            root.put("boardStyle", boardStyleId(boardStyle));
            root.put("pieceStyle", pieceStyleId(pieceStyle));
            JSONObject colorObject = new JSONObject();
            for (String key : COLOR_KEYS) {
                colorObject.put(key, hex(color(key)));
            }
            root.put("colors", colorObject);
            return root.toString(2) + "\n";
        } catch (Exception error) {
            return "{}";
        }
    }

    /** Parse a complete theme file matching the web theme schema, or return null. */
    static BoardTheme fromJson(String json) {
        if (json == null || json.trim().isEmpty()) return null;
        try {
            JSONObject root = new JSONObject(json);
            Object idValue = root.opt("id");
            Object nameValue = root.opt("name");
            Object schemeValue = root.opt("scheme");
            Object boardStyleValue = root.opt("boardStyle");
            Object pieceStyleValue = root.opt("pieceStyle");
            if (
                !(idValue instanceof String) ||
                !(nameValue instanceof String) ||
                !(schemeValue instanceof String) ||
                !(boardStyleValue instanceof String) ||
                !(pieceStyleValue instanceof String)
            ) {
                return null;
            }
            String id = (String) idValue;
            String name = (String) nameValue;
            String scheme = (String) schemeValue;
            String boardStyleId = (String) boardStyleValue;
            String pieceStyleId = (String) pieceStyleValue;
            if (
                id.length() < 1 ||
                id.length() > 64 ||
                !id.matches("[a-zA-Z0-9_-]+") ||
                name.length() < 1 ||
                name.length() > 60 ||
                !isScheme(scheme) ||
                !isBoardStyle(boardStyleId) ||
                !isPieceStyle(pieceStyleId)
            ) {
                return null;
            }
            int boardStyle = parseBoardStyle(boardStyleId);
            int pieceStyle = parsePieceStyle(pieceStyleId);
            Map<String, Integer> colors = new LinkedHashMap<>(BASE_COLORS);
            JSONObject source = root.optJSONObject("colors");
            if (source == null) return null;
            for (String key : COLOR_KEYS) {
                Object colorValue = source.opt(key);
                if (!(colorValue instanceof String)) return null;
                String colorText = (String) colorValue;
                if (!isThemeColor(colorText)) return null;
                Integer color = parseColorValue(colorText);
                if (color == null) return null;
                colors.put(key, color);
            }
            return new BoardTheme(id, name, scheme, boardStyle, pieceStyle, colors);
        } catch (Exception error) {
            return null;
        }
    }

    private static boolean isScheme(String value) {
        return "auto".equals(value) ||
            "dark".equals(value) ||
            "light".equals(value) ||
            "parchment".equals(value) ||
            "midnight".equals(value) ||
            "forest".equals(value) ||
            "crimson".equals(value) ||
            "solar".equals(value);
    }

    private static boolean isBoardStyle(String value) {
        return "classic".equals(value) ||
            "plain".equals(value) ||
            "contrast".equals(value);
    }

    private static boolean isPieceStyle(String value) {
        return "classic".equals(value) ||
            "flat".equals(value) ||
            "outline".equals(value);
    }

    private static boolean isThemeColor(String value) {
        return value != null &&
            value.length() >= 1 &&
            value.length() <= 64 &&
            value.matches("(?i)(#[0-9a-f]{3,8}|rgba?\\([^)]*\\)|[a-zA-Z]+)");
    }

    static String colorLabel(String key) {
        if ("boardLight".equals(key)) return "Square A";
        if ("boardDark".equals(key)) return "Square B";
        if ("bg".equals(key)) return "Canvas";
        if ("pieceLight".equals(key)) return "Piece A";
        if ("pieceDark".equals(key)) return "Piece B";
        if ("pieceInk".equals(key)) return "Ink";
        if ("promotedInk".equals(key)) return "Promoted";
        if ("pieceBorder".equals(key)) return "Border";
        if ("coord".equals(key)) return "Coords";
        if ("select".equals(key)) return "Selection";
        if ("grid".equals(key)) return "Grid";
        if ("legalEmpty".equals(key)) return "Legal empty";
        if ("legalCapture".equals(key)) return "Legal capture";
        if ("lastMove".equals(key)) return "Last move";
        if ("hover".equals(key)) return "Hover";
        if ("inspect".equals(key)) return "Inspector";
        return key;
    }

    /** `#rgb`, `#rrggbb`, `#rrggbbaa` or `rgb()/rgba()`; fallback: opaque black. */
    static int parseColor(String value) {
        Integer color = parseColorValue(value);
        return color == null ? 0xFF000000 : color;
    }

    static Integer parseThemeColor(String value) {
        return isThemeColor(value) ? parseColorValue(value) : null;
    }

    private static Integer parseColorValue(String value) {
        if (value == null) return null;
        String text = value.trim().toLowerCase(Locale.ROOT);
        try {
            if (text.startsWith("#")) {
                String hex = text.substring(1);
                if (hex.length() == 3) {
                    int r = Integer.parseInt(hex.substring(0, 1) + hex.substring(0, 1), 16);
                    int g = Integer.parseInt(hex.substring(1, 2) + hex.substring(1, 2), 16);
                    int b = Integer.parseInt(hex.substring(2, 3) + hex.substring(2, 3), 16);
                    return 0xFF000000 | (r << 16) | (g << 8) | b;
                }
                if (hex.length() == 4) {
                    int r = Integer.parseInt(hex.substring(0, 1) + hex.substring(0, 1), 16);
                    int g = Integer.parseInt(hex.substring(1, 2) + hex.substring(1, 2), 16);
                    int b = Integer.parseInt(hex.substring(2, 3) + hex.substring(2, 3), 16);
                    int a = Integer.parseInt(hex.substring(3, 4) + hex.substring(3, 4), 16);
                    return (a << 24) | (r << 16) | (g << 8) | b;
                }
                if (hex.length() == 6) {
                    return 0xFF000000 | Integer.parseInt(hex, 16);
                }
                if (hex.length() == 8) {
                    long rgba = Long.parseLong(hex, 16);
                    return (int) (((rgba & 0xFF) << 24) | ((rgba >>> 8) & 0xFFFFFF));
                }
            } else if ("transparent".equals(text)) {
                return 0x00000000;
            } else if (text.startsWith("rgb")) {
                int open = text.indexOf('(');
                int close = text.lastIndexOf(')');
                if (open >= 0 && close > open) {
                    String function = text.substring(0, open);
                    if (!"rgb".equals(function) && !"rgba".equals(function)) return null;
                    String components = text.substring(open + 1, close).trim();
                    String[] parts;
                    if (components.contains(",")) {
                        parts = components.split(",");
                    } else {
                        components = components.replace("/", " / ");
                        parts = components.trim().split("\\s+");
                        if (parts.length == 5 && "/".equals(parts[3])) {
                            parts = new String[] { parts[0], parts[1], parts[2], parts[4] };
                        }
                    }
                    if (parts.length != 3 && parts.length != 4) return null;
                    if (
                        !isChannel(parts[0]) ||
                        !isChannel(parts[1]) ||
                        !isChannel(parts[2]) ||
                        (parts.length == 4 && !isAlpha(parts[3]))
                    ) {
                        return null;
                    }
                    int r = channel(parts[0]);
                    int g = channel(parts[1]);
                    int b = channel(parts[2]);
                    int a = parts.length == 4 ? alpha(parts[3]) : 255;
                    return (clamp(a) << 24) | (clamp(r) << 16) | (clamp(g) << 8) | clamp(b);
                }
            } else {
                Integer named = CSS_COLORS.get(text);
                if (named != null) return named;
            }
        } catch (RuntimeException ignored) {
            return null;
        }
        return null;
    }

    private static float parseFloat(String raw, float fallback) {
        try {
            return Float.parseFloat(raw.trim());
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    private static int channel(String raw) {
        String value = raw.trim();
        if (value.endsWith("%")) {
            return Math.round(parseFloat(value.substring(0, value.length() - 1), 0f) * 2.55f);
        }
        return Math.round(parseFloat(value, 0f));
    }

    private static boolean isChannel(String raw) {
        return raw.trim().matches("[+-]?(?:[0-9]+(?:\\.[0-9]*)?|\\.[0-9]+)%?");
    }

    private static boolean isAlpha(String raw) {
        return raw.trim().matches("[+-]?(?:[0-9]+(?:\\.[0-9]*)?|\\.[0-9]+)%?");
    }

    private static int alpha(String raw) {
        String value = raw.trim();
        if (value.endsWith("%")) {
            return Math.round(parseFloat(value.substring(0, value.length() - 1), 0f) * 2.55f);
        }
        return Math.round(parseFloat(value, 1f) * 255f);
    }

    private static int clamp(int value) {
        return Math.max(0, Math.min(255, value));
    }

    /** Blend two opaque colours; used by the contrast board style. */
    static int mix(int from, int to, float t) {
        float k = Math.max(0f, Math.min(1f, t));
        int a = Math.round(((from >>> 24) & 0xFF) + (((to >>> 24) & 0xFF) - ((from >>> 24) & 0xFF)) * k);
        int r = Math.round(((from >>> 16) & 0xFF) + (((to >>> 16) & 0xFF) - ((from >>> 16) & 0xFF)) * k);
        int g = Math.round(((from >>> 8) & 0xFF) + (((to >>> 8) & 0xFF) - ((from >>> 8) & 0xFF)) * k);
        int b = Math.round((from & 0xFF) + ((to & 0xFF) - (from & 0xFF)) * k);
        return (a << 24) | (r << 16) | (g << 8) | b;
    }

    /**
     * Web-compatible hex string. Translucent colours keep their alpha as
     * {@code #rrggbbaa} so a theme exported here round-trips through the web
     * loader without losing the highlight opacity.
     */
    static String hex(int color) {
        int alpha = (color >>> 24) & 0xFF;
        if (alpha == 0xFF) {
            return String.format(
                Locale.ROOT,
                "#%02x%02x%02x",
                (color >>> 16) & 0xFF,
                (color >>> 8) & 0xFF,
                color & 0xFF
            );
        }
        return String.format(
            Locale.ROOT,
            "#%02x%02x%02x%02x",
            (color >>> 16) & 0xFF,
            (color >>> 8) & 0xFF,
            color & 0xFF,
            alpha
        );
    }
}
