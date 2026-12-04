package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.util.AttributeSet;
import android.view.View;

/**
 * Material/evaluation bar shown next to the board.
 *
 * The web frontend draws a vertical bar; on phones a horizontal bar below the
 * board is more legible, so this view keeps the same data and colours in a
 * compact horizontal form. Black's share follows the web formula
 * `50% + material / 10_000`, clamped to the full bar. The label is repeated at
 * the centre of each side so it always stays legible.
 */
public final class EvalBarView extends View {
    private static final float CAP = 10_000f;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint text = new Paint(Paint.ANTI_ALIAS_FLAG);

    private int material;
    private int eval;
    private boolean blackOnRight = true;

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

    @SuppressWarnings("deprecation")
    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        int width = getWidth();
        int height = getHeight();
        if (width <= 0 || height <= 0) return;

        float fraction = 0.5f + Math.max(-0.5f, Math.min(0.5f, material / CAP));
        float blackWidth = width * fraction;
        float whiteWidth = width - blackWidth;

        int whiteColor = getResources().getColor(R.color.text);
        int blackColor = getResources().getColor(R.color.deep_bg);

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
        paint.setColor(whiteColor);
        canvas.drawRect(whiteLeft, 0, whiteLeft + whiteWidth, height, paint);
        paint.setColor(blackColor);
        canvas.drawRect(blackLeft, 0, blackLeft + blackWidth, height, paint);

        // Border.
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1f);
        paint.setColor(getResources().getColor(R.color.border));
        canvas.drawRect(0, 0, width, height, paint);
        paint.setStyle(Paint.Style.FILL);

        String label = (material > 0 ? "+" : "") + material;
        float size = Math.max(9f, height * 0.58f);
        text.setTextSize(size);
        float baseline =
            height / 2f - (text.getFontMetrics().ascent + text.getFontMetrics().descent) / 2f;

        // Draw the score once per side so it never sits on a colour boundary.
        if (whiteWidth >= size * 2f) {
            text.setColor(blackColor);
            canvas.drawText(label, whiteLeft + whiteWidth / 2f, baseline, text);
        }
        if (blackWidth >= size * 2f) {
            text.setColor(whiteColor);
            canvas.drawText(label, blackLeft + blackWidth / 2f, baseline, text);
        }
    }

    /** Static evaluation, exposed for the Position panel. */
    public int evalScore() {
        return eval;
    }
}
