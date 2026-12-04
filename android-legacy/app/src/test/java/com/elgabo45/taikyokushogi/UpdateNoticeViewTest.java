package com.elgabo45.taikyokushogi;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.view.ContextThemeWrapper;
import android.view.LayoutInflater;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

import java.util.concurrent.atomic.AtomicBoolean;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 28)
public final class UpdateNoticeViewTest {
    @Test
    public void updateNoticeIsHiddenUntilAnUpdateIsAvailableAndCanBeDismissed() {
        Context context = new ContextThemeWrapper(
            RuntimeEnvironment.getApplication(), R.style.AppTheme);
        LinearLayout parent = new LinearLayout(context);
        View header = LayoutInflater.from(context).inflate(
            R.layout.view_header, parent, false);
        UpdateNoticeView notice = header.findViewById(R.id.update_notice);

        assertEquals(View.GONE, notice.getVisibility());

        AtomicBoolean opened = new AtomicBoolean();
        AtomicBoolean dismissed = new AtomicBoolean();
        notice.showUpdate(
            "v6.0.6",
            view -> opened.set(true),
            view -> {
                dismissed.set(true);
                notice.hideNotice();
            });

        assertEquals(View.VISIBLE, notice.getVisibility());
        assertEquals(
            context.getString(R.string.update_available, "v6.0.6"),
            ((TextView) notice.findViewById(R.id.update_notice_message))
                .getText().toString());
        ((Button) notice.findViewById(R.id.update_notice_download)).performClick();
        assertTrue(opened.get());

        ((Button) notice.findViewById(R.id.update_notice_dismiss)).performClick();
        assertTrue(dismissed.get());
        assertEquals(View.GONE, notice.getVisibility());
    }

    @Test
    public void onlyStrictlyNewerSemanticVersionsTriggerAnUpdate() {
        assertTrue(UpdateNoticeView.isNewerVersion("6.1.0", "v6.0.6"));
        assertTrue(UpdateNoticeView.isNewerVersion("6.1.0", "v6.1.0"));
        assertTrue(UpdateNoticeView.isNewerVersion("6.1.0", "v7.0.0"));
        assertFalse(UpdateNoticeView.isNewerVersion("6.1.0", "v6.1.0"));
        assertFalse(UpdateNoticeView.isNewerVersion("6.1.0", "v6.0.4"));
        assertFalse(UpdateNoticeView.isNewerVersion("6.1.0", "development"));
    }
}
