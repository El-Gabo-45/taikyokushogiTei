package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.content.res.Configuration;
import android.os.Build;

import java.util.Locale;

/**
 * Page colour schemes ported from {@code web/src/styles/vars.css}.
 *
 * A web theme's {@code scheme} field picks one of these palettes for the
 * header, panels, buttons and text, exactly like the browser's
 * {@code data-theme} attribute. The board palette still comes from
 * {@link BoardTheme}; this class only owns the native chrome around it.
 */
final class PageTheme {
    final String id;
    final boolean light;
    final int bg;
    final int panel;
    final int deep;
    final int border;
    final int accent;
    final int accent2;
    final int text;
    final int muted;
    final int ok;
    final int warn;
    final int err;
    final int buttonBg;
    final int buttonFg;
    final int accentFg;
    final int focus;

    private PageTheme(
        String id,
        boolean light,
        int bg,
        int panel,
        int deep,
        int border,
        int accent,
        int accent2,
        int text,
        int muted,
        int ok,
        int warn,
        int err,
        int buttonBg,
        int buttonFg,
        int accentFg,
        int focus
    ) {
        this.id = id;
        this.light = light;
        this.bg = bg;
        this.panel = panel;
        this.deep = deep;
        this.border = border;
        this.accent = accent;
        this.accent2 = accent2;
        this.text = text;
        this.muted = muted;
        this.ok = ok;
        this.warn = warn;
        this.err = err;
        this.buttonBg = buttonBg;
        this.buttonFg = buttonFg;
        this.accentFg = accentFg;
        this.focus = focus;
    }

    static final PageTheme DARK = new PageTheme(
        "dark", false,
        0xFF1A1A2E, 0xFF16213E, 0xFF0A0A1A, 0xFF0F3460,
        0xFFF0526C, 0xFF4A90D9, 0xFFE0E0E0, 0xFF8A8FA8,
        0xFF5CB85C, 0xFFE8B84A, 0xFFD9534F,
        0xFF13294B, 0xFFE0E0E0, 0xFF08131D, 0xFFFFD700
    );

    static final PageTheme LIGHT = new PageTheme(
        "light", true,
        0xFFF4F5F8, 0xFFFFFFFF, 0xFFE8EAF0, 0xFFC8CEDB,
        0xFFC0223C, 0xFF1668B0, 0xFF1B2030, 0xFF5A6070,
        0xFF5CB85C, 0xFFE8B84A, 0xFFD9534F,
        0xFFE3E7EF, 0xFF1B2030, 0xFFFFFFFF, 0xFFA86000
    );

    static final PageTheme PARCHMENT = new PageTheme(
        "parchment", true,
        0xFFEFE9D8, 0xFFFAF7EF, 0xFFE6DFCC, 0xFFC9C2B0,
        0xFF2F5D50, 0xFF3578C5, 0xFF272822, 0xFF6A6356,
        0xFF5CB85C, 0xFFE8B84A, 0xFFD9534F,
        0xFFE6DFCC, 0xFF272822, 0xFFFFFFFF, 0xFFC47A2C
    );

    static final PageTheme MIDNIGHT = new PageTheme(
        "midnight", false,
        0xFF0B1020, 0xFF141C34, 0xFF070B16, 0xFF2B3A63,
        0xFFFFD166, 0xFF7AA2F7, 0xFFDCE3F5, 0xFF8A99BD,
        0xFF5CB85C, 0xFFE8B84A, 0xFFD9534F,
        0xFF1A2542, 0xFFDCE3F5, 0xFF0B1020, 0xFFFFD166
    );

    static final PageTheme FOREST = new PageTheme(
        "forest", false,
        0xFF101C14, 0xFF172A1D, 0xFF0A120C, 0xFF2F5137,
        0xFFF2C14E, 0xFF7EE081, 0xFFE4EFDF, 0xFF8BA482,
        0xFF5CB85C, 0xFFE8B84A, 0xFFD9534F,
        0xFF1F3525, 0xFFE4EFDF, 0xFF101C14, 0xFFF2C14E
    );

    static final PageTheme CRIMSON = new PageTheme(
        "crimson", false,
        0xFF23131A, 0xFF331B25, 0xFF160B10, 0xFF5C2C3A,
        0xFFFF9F68, 0xFFE07A8F, 0xFFF5E3E5, 0xFFA88B83,
        0xFF5CB85C, 0xFFE8B84A, 0xFFD9534F,
        0xFF3D202B, 0xFFF5E3E5, 0xFF23131A, 0xFFFFD166
    );

    static final PageTheme SOLAR = new PageTheme(
        "solar", true,
        0xFFFDF3DC, 0xFFFFFAF0, 0xFFF0E2C0, 0xFFD8BD82,
        0xFFC47A2C, 0xFF3A8FB7, 0xFF4A3510, 0xFF7A6640,
        0xFF5CB85C, 0xFFE8B84A, 0xFFD9534F,
        0xFFF0E2C0, 0xFF4A3510, 0xFFFFFFFF, 0xFFC47A2C
    );

    /** Map a web theme's {@code scheme} to its page palette. */
    static PageTheme resolve(String scheme, Context context) {
        String key = scheme == null ? "auto" : scheme.trim().toLowerCase(Locale.ROOT);
        if ("light".equals(key)) return LIGHT;
        if ("parchment".equals(key)) return PARCHMENT;
        if ("midnight".equals(key)) return MIDNIGHT;
        if ("forest".equals(key)) return FOREST;
        if ("crimson".equals(key)) return CRIMSON;
        if ("solar".equals(key)) return SOLAR;
        if ("dark".equals(key)) return DARK;
        return auto(context);
    }

    /**
     * {@code auto} follows the OS colour scheme on devices that have one
     * (API 29+). Older Android versions have no system dark mode, so keep the
     * app's long-standing dark chrome there.
     */
    private static PageTheme auto(Context context) {
        if (Build.VERSION.SDK_INT < 29) return DARK;
        int mode = context.getResources().getConfiguration().uiMode
            & Configuration.UI_MODE_NIGHT_MASK;
        return mode == Configuration.UI_MODE_NIGHT_YES ? DARK : LIGHT;
    }

    int buttonPressed() {
        return BoardTheme.mix(buttonBg, accent2, 0.30f);
    }

    int buttonDisabled() {
        return BoardTheme.mix(buttonBg, bg, 0.45f);
    }
}
