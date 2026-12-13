package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.content.res.Resources;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.StateListDrawable;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ListView;
import android.widget.ProgressBar;
import android.widget.SeekBar;
import android.widget.Spinner;
import android.widget.TextView;

/**
 * Applies a {@link PageTheme} to the native view tree.
 *
 * Roles are detected once from the XML colours/backgrounds and remembered in a
 * keyed tag, so repeated theme edits (a colour picker change, for example) only
 * repaint the palette instead of re-guessing every widget.
 */
final class UiTheme {
    private static final int ROLE_NONE = 0;
    private static final int ROLE_TEXT = 1;
    private static final int ROLE_MUTED = 2;
    private static final int ROLE_ACCENT2 = 3;
    private static final int ROLE_ACCENT = 4;
    private static final int ROLE_OK = 5;
    private static final int ROLE_WARN = 6;
    private static final int ROLE_ERR = 7;
    private static final int ROLE_BUTTON = 8;
    private static final int ROLE_PANEL = 9;
    private static final int ROLE_BADGE = 10;
    private static final int ROLE_INPUT = 11;
    private static final int ROLE_DIVIDER = 12;
    private static final int ROLE_PAGE = 13;

    private UiTheme() { }

    static void apply(Context context, View root, PageTheme palette) {
        Resources res = context.getResources();
        Colors colors = new Colors(res);
        applyView(context, root, palette, colors);
    }

    /**
     * Keep a dynamically built view's own background and colours. Used by the
     * theme gallery and colour swatches, whose fills are palette previews and
     * must not be replaced by the generic panel/button styling.
     */
    static void preserve(View view) {
        view.setTag(R.id.theme_role, ROLE_NONE);
    }

    /**
     * Paint a toolbar toggle. Active options use the accent fill and
     * accent-foreground text, mirroring the web buttons' {@code aria-pressed}
     * style instead of appending a check mark to the label.
     */
    static void applyToggle(
        Context context,
        View view,
        PageTheme palette,
        boolean active
    ) {
        view.setTag(R.id.theme_role, ROLE_BUTTON);
        if (view instanceof TextView) {
            ((TextView) view).setTextColor(
                active ? palette.accentFg : palette.buttonFg
            );
        }
        setBackground(
            view,
            active ? activeButton(context, palette) : button(context, palette)
        );
    }

    private static void applyView(
        Context context,
        View view,
        PageTheme palette,
        Colors colors
    ) {
        int role = classify(view, colors);
        view.setTag(R.id.theme_role, role);
        switch (role) {
            case ROLE_TEXT:
                ((TextView) view).setTextColor(palette.text);
                break;
            case ROLE_MUTED:
                ((TextView) view).setTextColor(palette.muted);
                break;
            case ROLE_ACCENT2:
                ((TextView) view).setTextColor(palette.accent2);
                break;
            case ROLE_ACCENT:
                ((TextView) view).setTextColor(palette.accent);
                break;
            case ROLE_OK:
                ((TextView) view).setTextColor(palette.ok);
                break;
            case ROLE_WARN:
                ((TextView) view).setTextColor(palette.warn);
                break;
            case ROLE_ERR:
                ((TextView) view).setTextColor(palette.err);
                break;
            case ROLE_BUTTON:
                ((TextView) view).setTextColor(palette.buttonFg);
                setBackground(view, button(context, palette));
                break;
            case ROLE_PANEL:
                setBackground(view, panel(context, palette, false));
                break;
            case ROLE_BADGE:
                setBackground(view, panel(context, palette, true));
                break;
            case ROLE_INPUT: {
                TextView input = (TextView) view;
                input.setTextColor(palette.text);
                input.setHintTextColor(palette.muted);
                setBackground(view, input(context, palette));
                break;
            }
            case ROLE_DIVIDER:
                view.setBackgroundColor(palette.border);
                break;
            case ROLE_PAGE:
                view.setBackgroundColor(palette.bg);
                break;
            default:
                break;
        }
        if (view instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) view;
            for (int i = 0; i < group.getChildCount(); i++) {
                applyView(context, group.getChildAt(i), palette, colors);
            }
        }
    }

    private static int classify(View view, Colors colors) {
        Object tag = view.getTag(R.id.theme_role);
        if (tag instanceof Integer) return (Integer) tag;

        if (view instanceof Button) return ROLE_BUTTON;
        if (view instanceof EditText) return ROLE_INPUT;
        // These keep the platform widget drawing, which follows the Holo
        // light/dark base theme chosen in onCreate.
        if (
            view instanceof Spinner ||
            view instanceof SeekBar ||
            view instanceof ProgressBar ||
            view instanceof ListView
        ) {
            return ROLE_NONE;
        }

        Drawable background = view.getBackground();
        if (background instanceof GradientDrawable) {
            return view.getId() == R.id.engine_badge ? ROLE_BADGE : ROLE_PANEL;
        }
        if (background instanceof ColorDrawable) {
            int color = ((ColorDrawable) background).getColor();
            if (color == colors.border) return ROLE_DIVIDER;
            if (color == colors.page) return ROLE_PAGE;
        }
        if (view instanceof TextView) {
            int color = ((TextView) view).getCurrentTextColor();
            if (color == colors.text) return ROLE_TEXT;
            if (color == colors.muted) return ROLE_MUTED;
            if (color == colors.accent2) return ROLE_ACCENT2;
            if (color == colors.accent) return ROLE_ACCENT;
            if (color == colors.ok) return ROLE_OK;
            if (color == colors.warn) return ROLE_WARN;
            if (color == colors.err) return ROLE_ERR;
        }
        return ROLE_NONE;
    }

    @SuppressWarnings("deprecation")
    private static void setBackground(View view, Drawable drawable) {
        view.setBackgroundDrawable(drawable);
    }

    private static Drawable panel(Context context, PageTheme palette, boolean badge) {
        return shape(
            context,
            palette.panel,
            badge ? palette.accent2 : palette.border,
            badge ? 10f : 6f
        );
    }

    private static Drawable input(Context context, PageTheme palette) {
        return shape(context, palette.bg, palette.border, 3f);
    }

    private static Drawable button(Context context, PageTheme palette) {
        StateListDrawable states = new StateListDrawable();
        states.addState(
            new int[] { android.R.attr.state_pressed },
            shape(context, palette.buttonPressed(), palette.accent2, 4f)
        );
        states.addState(
            new int[] { -android.R.attr.state_enabled },
            shape(context, palette.buttonDisabled(), palette.border, 4f)
        );
        states.addState(
            new int[] { },
            shape(context, palette.buttonBg, palette.border, 4f)
        );
        return states;
    }

    private static Drawable activeButton(Context context, PageTheme palette) {
        StateListDrawable states = new StateListDrawable();
        states.addState(
            new int[] { android.R.attr.state_pressed },
            shape(
                context,
                BoardTheme.mix(palette.accent, palette.bg, 0.22f),
                palette.accent,
                4f
            )
        );
        states.addState(
            new int[] { -android.R.attr.state_enabled },
            shape(context, palette.buttonDisabled(), palette.border, 4f)
        );
        states.addState(
            new int[] { },
            shape(context, palette.accent, palette.accent, 4f)
        );
        return states;
    }

    private static GradientDrawable shape(
        Context context,
        int fill,
        int stroke,
        float radiusDp
    ) {
        float density = context.getResources().getDisplayMetrics().density;
        GradientDrawable drawable = new GradientDrawable();
        drawable.setShape(GradientDrawable.RECTANGLE);
        drawable.setColor(fill);
        drawable.setCornerRadius(radiusDp * density);
        drawable.setStroke(Math.max(1, Math.round(density)), stroke);
        return drawable;
    }

    /** XML colours, captured before the first palette is applied. */
    private static final class Colors {
        final int text;
        final int muted;
        final int accent2;
        final int accent;
        final int ok;
        final int warn;
        final int err;
        final int border;
        final int page;

        @SuppressWarnings("deprecation")
        Colors(Resources res) {
            text = res.getColor(R.color.text);
            muted = res.getColor(R.color.muted);
            accent2 = res.getColor(R.color.accent_2);
            accent = res.getColor(R.color.accent);
            ok = res.getColor(R.color.ok);
            warn = res.getColor(R.color.warn);
            err = res.getColor(R.color.err);
            border = res.getColor(R.color.border);
            page = res.getColor(R.color.page_bg);
        }
    }
}
