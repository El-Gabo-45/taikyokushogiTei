package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

public final class UpdateNoticeView extends LinearLayout {
    private static final Pattern VERSION = Pattern.compile(
        "^v?(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)$");

    private TextView message;
    private Button download;
    private Button dismiss;

    public UpdateNoticeView(Context context) {
        super(context);
        initialize(context);
    }

    public UpdateNoticeView(Context context, AttributeSet attrs) {
        super(context, attrs);
        initialize(context);
    }

    public UpdateNoticeView(Context context, AttributeSet attrs, int defStyleAttr) {
        super(context, attrs, defStyleAttr);
        initialize(context);
    }

    private void initialize(Context context) {
        float density = getResources().getDisplayMetrics().density;
        int padding = Math.round(8 * density);
        setOrientation(HORIZONTAL);
        setGravity(Gravity.CENTER_VERTICAL);
        setPadding(padding, padding, padding, padding);
        setBackgroundResource(R.drawable.panel_bg);
        setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);

        message = new TextView(context);
        message.setId(R.id.update_notice_message);
        message.setTextColor(getResources().getColor(R.color.text));
        message.setTextSize(13);
        message.setMaxLines(2);
        addView(message, new LayoutParams(0, LayoutParams.WRAP_CONTENT, 1));

        download = new Button(context);
        download.setId(R.id.update_notice_download);
        download.setText(R.string.update_download);
        download.setAllCaps(false);
        addView(download, new LayoutParams(
            LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT));

        dismiss = new Button(context);
        dismiss.setId(R.id.update_notice_dismiss);
        dismiss.setText(R.string.update_dismiss);
        dismiss.setContentDescription(
            context.getString(R.string.update_dismiss_description));
        dismiss.setAllCaps(false);
        addView(dismiss, new LayoutParams(
            LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT));

        setVisibility(GONE);
    }

    public void showUpdate(
        String version,
        OnClickListener onDownload,
        OnClickListener onDismiss
    ) {
        message.setText(getContext().getString(R.string.update_available, version));
        download.setOnClickListener(onDownload);
        dismiss.setOnClickListener(onDismiss);
        setVisibility(VISIBLE);
    }

    public void hideNotice() {
        setVisibility(GONE);
    }

    public static boolean isNewerVersion(String current, String candidate) {
        long[] currentParts = parseVersion(current);
        long[] candidateParts = parseVersion(candidate);
        if (currentParts == null || candidateParts == null) return false;

        for (int index = 0; index < currentParts.length; index++) {
            if (candidateParts[index] != currentParts[index]) {
                return candidateParts[index] > currentParts[index];
            }
        }
        return false;
    }

    private static long[] parseVersion(String value) {
        if (value == null) return null;
        Matcher match = VERSION.matcher(value);
        if (!match.matches()) return null;
        try {
            return new long[] {
                Long.parseLong(match.group(1)),
                Long.parseLong(match.group(2)),
                Long.parseLong(match.group(3))
            };
        } catch (NumberFormatException error) {
            return null;
        }
    }
}
