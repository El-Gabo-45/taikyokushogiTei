package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.util.AttributeSet;
import android.view.View;

/**
 * Material/evaluation bar shown next to the board.
 *
 * Mirrors the web frontend's {@code .eval-bar}: White fills one side, Black the
 * other, a focus-coloured marker sits at the boundary, and a single score
 * label is centred over the bar. The web draws the bar vertically; on phones a
 * horizontal bar below the board is more legible, so the same data, colours
 * and label style are kept in a compact horizontal form. Black's share follows
 * the web formula {@code 50% + material / 10_000}, clamped to the full bar.
 */
public final class EvalBarView extends View {
    private static final float CAP = 10_000f;
    private static final int WHITE = 0xFFF0F0F5;
    private static final int BLACK = 0xFF1B1B1F;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint text = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint.FontMetrics metrics = new Paint.FontMetrics();
    private final RectF chip = new RectF();

    private int material;
    private int eval;
    private boolean blackOnRight = true;
    private PageTheme palette;

    public EvalBarView(Context context) {
        super(context);
        init();
    }

    public EvalBarView(Context context, AttributeSet attrs) {
        super(context, attrs);
        init();
    }

    public EvalBarView(Context context, AttributeSet attrs, int defStyleAttr) {
        super(context, attrs, defStyleAttr);
        init();
    }

    private void init() {
        text.setTextAlign(Paint.Align.CENTER);
        text.setFakeBoldText(true);
    }

    public void setScores(int materialScore, int evalScore) {
        material = materialScore;
        eval = evalScore;
        invalidate();
    }

    /** Black on the right when {@code right} is true, on the left otherwise. */
    public void setEvalSide(boolean right) {
        blackOnRight = right;
        invalidate();
    }

    /** Page palette used by the label chip and the bar border. */
    public void setPalette(PageTheme page) {
        palette = page;
        invalidate();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        int width = getWidth();
        int height = getHeight();
        if (width <= 0 || height <= 0) return;

        float fraction = 0.5f + Math.max(-0.5f, Math.min(0.5f, material / CAP));
        float blackWidth = width * fraction;
        float whiteWidth = width - blackWidth;

        float whiteLeft;
        float blackLeft;
        if (blackOnRight) {
            whiteLeft = 0f;
            blackLeft = whiteWidth;
        } else {
            blackLeft = 0f;
            whiteLeft = blackWidth;
        }

        paint.setStyle(Paint.Style.FILL);
        paint.setColor(WHITE);
        canvas.drawRect(whiteLeft, 0, whiteLeft + whiteWidth, height, paint);
        paint.setColor(BLACK);
        canvas.drawRect(blackLeft, 0, blackLeft + blackWidth, height, paint);

        // Focus marker at the colour boundary, like the web bar's top border.
        float boundary = whiteLeft + whiteWidth;
        paint.setColor(palette == null ? 0xFFFFD700 : palette.focus);
        canvas.drawRect(boundary - 1f, 0f, boundary + 1f, height, paint);

        // A single centred score, as in the web/Tauri bar.
        String label = (material > 0 ? "+" : "") + material;
        float size = Math.max(9f, height * 0.52f);
        text.setTextSize(size);
        text.getFontMetrics(metrics);
        float textWidth = text.measureText(label);
        float padX = Math.max(2f, height * 0.10f);
        float padY = Math.max(1f, height * 0.05f);
        float chipWidth = textWidth + padX * 2f;
        float chipHeight = (metrics.descent - metrics.ascent) + padY * 2f;
        float cx = width / 2f;
        float cy = height / 2f;
        float radius = Math.max(2f, height * 0.14f);

        paint.setColor(palette == null ? 0xFF16213E : palette.panel);
        chip.set(
            cx - chipWidth / 2f,
            cy - chipHeight / 2f,
            cx + chipWidth / 2f,
            cy + chipHeight / 2f
        );
        canvas.drawRoundRect(chip, radius, radius, paint);

        text.setColor(palette == null ? 0xFFE0E0E0 : palette.text);
        float baseline = cy - (metrics.ascent + metrics.descent) / 2f;
        canvas.drawText(label, cx, baseline, text);

        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1f);
        paint.setColor(palette == null ? 0xFF0F3460 : palette.border);
        canvas.drawRect(0, 0, width, height, paint);
        paint.setStyle(Paint.Style.FILL);
    }

    /** Static evaluation, exposed for the Position panel. */
    public int evalScore() {
        return eval;
    }
}
