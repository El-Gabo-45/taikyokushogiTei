package com.elgabo45.taikyokushogi;

import android.content.SharedPreferences;

import org.json.JSONArray;

import java.util.ArrayList;
import java.util.List;

/** Persistence helpers for custom board themes stored in SharedPreferences. */
final class ThemeStore {
    private static final String KEY_THEMES = "custom_themes";
    private static final String KEY_LEGACY = "custom_theme";

    private ThemeStore() {}

    static List<BoardTheme> load(SharedPreferences prefs) {
        List<BoardTheme> out = new ArrayList<BoardTheme>();
        String saved = prefs.getString(KEY_THEMES, null);
        if (saved != null) {
            try {
                JSONArray themes = new JSONArray(saved);
                for (int i = 0; i < themes.length(); i++) {
                    BoardTheme theme = BoardTheme.fromJson(themes.optString(i, ""));
                    if (theme != null && !BoardTheme.isBuiltin(theme.id)) {
                        upsert(out, theme);
                    }
                }
            } catch (Exception ignored) {
                out.clear();
            }
            return out;
        }
        String legacy = prefs.getString(KEY_LEGACY, null);
        BoardTheme theme = legacy == null ? null : BoardTheme.fromJson(legacy);
        if (theme != null && !BoardTheme.isBuiltin(theme.id)) {
            upsert(out, theme);
        }
        return out;
    }

    static void persist(SharedPreferences prefs, List<BoardTheme> themes) {
        JSONArray arr = new JSONArray();
        for (BoardTheme theme : themes) {
            arr.put(theme.toJson());
        }
        prefs.edit()
            .putString(KEY_THEMES, arr.toString())
            .remove(KEY_LEGACY)
            .apply();
    }

    static BoardTheme find(List<BoardTheme> themes, String id) {
        for (BoardTheme theme : themes) {
            if (theme.id.equals(id)) return theme;
        }
        return null;
    }

    static void upsert(List<BoardTheme> themes, BoardTheme theme) {
        for (int i = 0; i < themes.size(); i++) {
            if (themes.get(i).id.equals(theme.id)) {
                themes.remove(i);
                break;
            }
        }
        themes.add(theme);
    }
}
