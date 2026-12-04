package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.util.AttributeSet;
import android.view.View;

import org.json.JSONArray;

/**
 * Material-balance sparkline for the Position sidebar.
 *
 * Mirrors the web canvas chart: a centred zero line, a value scaled against
 * the largest absolute score in the game, an accent-coloured line and a green
 * or red dot on the latest ply.
 */
public final class ScoreChartView extends View {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint line = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path path = new Path();
    private int[] scores = new int[0];

    public ScoreChartView(Context context) {
        super(context);
        init();
    }

    public ScoreChartView(Context context, AttributeSet attrs) {
        super(context, attrs);
        init();
    }

    public ScoreChartView(Context context, AttributeSet attrs, int defStyleAttr) {
        super(context, attrs, defStyleAttr);
        init();
    }

    private void init() {
        line.setStyle(Paint.Style.STROKE);
        line.setStrokeWidth(3f);
        line.setColor(0xFF4A90D9);
        paint.setStyle(Paint.Style.FILL);
    }

    public void setScores(JSONArray values) {
        if (values == null) {
            scores = new int[0];
        } else {
            scores = new int[values.length()];
            for (int i = 0; i < values.length(); i++) {
                scores[i] = values.optInt(i, 0);
            }
        }
        invalidate();
    }

    public void setScores(int[] values) {
        scores = values == null ? new int[0] : values.clone();
        invalidate();
    }

    @SuppressWarnings("deprecation")
    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        int width = getWidth();
        int height = getHeight();
        if (width <= 0 || height <= 0) return;

        int panel = getResources().getColor(R.color.panel_bg);
        int accent = getResources().getColor(R.color.accent_2);
        int okColor = getResources().getColor(R.color.ok);
        int errColor = getResources().getColor(R.color.err);

        canvas.drawColor(panel);

        float pad = 6f;
        float centerY = height / 2f;

        // Zero line.
        paint.setColor(0x33FFFFFF);
        paint.setStrokeWidth(1f);
        canvas.drawLine(pad, centerY, width - pad, centerY, paint);

        if (scores.length == 0) return;

        int maxAbs = 1;
        for (int value : scores) maxAbs = Math.max(maxAbs, Math.abs(value));
        float usableW = Math.max(1f, width - pad * 2f);
        float usableH = Math.max(1f, height - pad * 2f);
        float step = scores.length > 1 ? usableW / (scores.length - 1) : 0f;

        path.reset();
        float lastX = pad;
        float lastY = centerY;
        for (int i = 0; i < scores.length; i++) {
            float x = pad + i * step;
            float y = pad + usableH / 2f - (scores[i] / (float) maxAbs) * (usableH / 2f);
            if (i == 0) path.moveTo(x, y);
            else path.lineTo(x, y);
            lastX = x;
            lastY = y;
        }
        line.setColor(accent);
        canvas.drawPath(path, line);

        paint.setColor(scores[scores.length - 1] >= 0 ? okColor : errColor);
        canvas.drawCircle(lastX, lastY, 4f, paint);
    }
}
