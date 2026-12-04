package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.DashPathEffect;
import android.graphics.Paint;
import android.graphics.Path;
import android.util.AttributeSet;
import android.view.View;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Canvas movement diagram for the piece inspector. */
public final class MovementDiagramView extends View {
    private static final int[][] DIRECTIONS = {
        { 0, -1 }, { 1, -1 }, { 1, 0 }, { 1, 1 },
        { 0, 1 }, { -1, 1 }, { -1, 0 }, { -1, -1 }
    };

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path arrow = new Path();
    private final List<int[]> slides = new ArrayList<>();
    private final List<int[]> jumps = new ArrayList<>();
    private final List<Integer> rangeCapture = new ArrayList<>();
    private PageTheme palette = PageTheme.DARK;
    private String glyph = "";
    private String hook;
    private int area;
    private int radius = 1;

    public MovementDiagramView(Context context, AttributeSet attrs) {
        super(context, attrs);
        setLayerType(View.LAYER_TYPE_SOFTWARE, null);
    }

    void setPieceInfo(JSONObject info, String pieceGlyph) {
        slides.clear();
        jumps.clear();
        rangeCapture.clear();
        glyph = pieceGlyph;
        hook = info.optString("hook", null);
        if (hook != null && hook.isEmpty()) hook = null;
        area = Math.max(0, info.optInt("area", 0));
        radius = Math.max(1, Math.min(5, area));

        int[] ranges = new int[DIRECTIONS.length];
        Arrays.fill(ranges, -1);
        JSONArray slideList = info.optJSONArray("slides");
        if (slideList != null) {
            for (int i = 0; i < slideList.length(); i++) {
                JSONArray ray = slideList.optJSONArray(i);
                if (ray == null) continue;
                int direction = ray.optInt(0, -1);
                int range = ray.optInt(1, 0);
                if (direction < 0 || direction >= DIRECTIONS.length) continue;
                range = Math.max(0, range);
                if (ranges[direction] < 0 || range == 0 || ranges[direction] != 0 && range > ranges[direction]) {
                    ranges[direction] = range;
                }
            }
        }
        for (int direction = 0; direction < ranges.length; direction++) {
            if (ranges[direction] < 0) continue;
            slides.add(new int[] { direction, ranges[direction] });
            radius = Math.max(radius, ranges[direction] == 0 ? 5 : Math.min(ranges[direction], 5));
        }

        JSONArray jumpList = info.optJSONArray("jumps");
        if (jumpList != null) {
            for (int i = 0; i < jumpList.length(); i++) {
                JSONArray jump = jumpList.optJSONArray(i);
                if (jump == null) continue;
                int row = jump.optInt(0, 0);
                int col = jump.optInt(1, 0);
                if (row == 0 && col == 0) continue;
                jumps.add(new int[] { row, col });
                radius = Math.max(radius, Math.min(5, Math.max(Math.abs(row), Math.abs(col))));
            }
        }

        JSONArray captures = info.optJSONArray("range_capture");
        if (captures != null) {
            for (int i = 0; i < captures.length(); i++) {
                int direction = captures.optInt(i, -1);
                if (
                    direction >= 0 &&
                    direction < DIRECTIONS.length &&
                    !rangeCapture.contains(direction)
                ) {
                    rangeCapture.add(direction);
                }
            }
        }

        if (hook != null) radius = Math.max(radius, 2);
        radius = Math.max(1, Math.min(5, radius));
        requestLayout();
        invalidate();
    }

    void setPalette(PageTheme value) {
        palette = value;
        invalidate();
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        float sideDp = Math.min(210f, 22f * (radius * 2 + 1));
        int side = Math.round(sideDp * getResources().getDisplayMetrics().density);
        int width = resolveSize(side, widthMeasureSpec);
        int height = resolveSize(Math.min(side, width), heightMeasureSpec);
        setMeasuredDimension(width, height);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float side = Math.min(getWidth(), getHeight());
        if (side <= 0f) return;
        float cell = side / (radius * 2 + 1);
        float left = (getWidth() - side) / 2f;
        float top = (getHeight() - side) / 2f;
        float centerX = left + side / 2f;
        float centerY = top + side / 2f;

        paint.setStyle(Paint.Style.FILL);
        paint.setColor(palette.deep);
        canvas.drawRect(left, top, left + side, top + side, paint);

        drawGrid(canvas, left, top, side, cell);
        for (int direction : rangeCapture) {
            drawRay(canvas, centerX, centerY, cell, direction, radius, palette.warn, true, true);
        }
        for (int[] slide : slides) {
            int steps = slide[1] == 0 ? radius : Math.min(slide[1], radius);
            if (steps == 1) {
                int[] vector = DIRECTIONS[slide[0]];
                drawStep(canvas, centerX + vector[0] * cell, centerY + vector[1] * cell, cell);
            } else {
                boolean unlimited = slide[1] == 0 || slide[1] > radius;
                drawRay(canvas, centerX, centerY, cell, slide[0], steps, palette.accent2, unlimited, false);
            }
        }
        drawJumps(canvas, centerX, centerY, cell);
        drawToken(canvas, centerX, centerY, cell);
    }

    private void drawRay(
        Canvas canvas,
        float x,
        float y,
        float cell,
        int direction,
        int steps,
        int color,
        boolean hasArrow,
        boolean capture
    ) {
        int[] vector = DIRECTIONS[direction];
        float endX = x + vector[0] * cell * steps;
        float endY = y + vector[1] * cell * steps;
        paint.setColor(color);
        paint.setStrokeWidth(Math.max(1f, cell * (capture ? 2.8f / 22f : 1.6f / 22f)));
        paint.setStrokeCap(Paint.Cap.ROUND);
        if (!capture && hasArrow) {
            paint.setPathEffect(new DashPathEffect(
                new float[] { cell * 3f / 22f, cell * 2f / 22f },
                0f
            ));
        }
        canvas.drawLine(x, y, endX, endY, paint);
        paint.setPathEffect(null);
        if (hasArrow) {
            float unit = Math.max(1f, cell * 0.2f);
            float baseX = endX - vector[0] * unit;
            float baseY = endY - vector[1] * unit;
            float normalX = -vector[1] * unit * 0.65f;
            float normalY = vector[0] * unit * 0.65f;
            arrow.reset();
            arrow.moveTo(endX, endY);
            arrow.lineTo(baseX + normalX, baseY + normalY);
            arrow.lineTo(baseX - normalX, baseY - normalY);
            arrow.close();
            paint.setStyle(Paint.Style.FILL);
            canvas.drawPath(arrow, paint);
            paint.setStyle(Paint.Style.STROKE);
        } else {
            paint.setStyle(Paint.Style.FILL);
            canvas.drawCircle(endX, endY, cell * 2.5f / 22f, paint);
            paint.setStyle(Paint.Style.STROKE);
        }
    }

    private void drawStep(Canvas canvas, float x, float y, float cell) {
        paint.setColor(palette.deep);
        paint.setStyle(Paint.Style.FILL);
        canvas.drawCircle(x, y, cell * 4f / 22f, paint);
        paint.setColor(palette.text);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(Math.max(1f, cell * 1.4f / 22f));
        canvas.drawCircle(x, y, cell * 4f / 22f, paint);
    }

    private void drawJumps(Canvas canvas, float x, float y, float cell) {
        paint.setStyle(Paint.Style.FILL);
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setTextSize(cell * 13f / 22f);
        paint.setColor(palette.ok);
        Paint.FontMetrics metrics = paint.getFontMetrics();
        float baselineOffset = -(metrics.ascent + metrics.descent) / 2f;
        for (int[] jump : jumps) {
            if (Math.abs(jump[0]) > radius || Math.abs(jump[1]) > radius) continue;
            canvas.drawText(
                "☆",
                x + jump[1] * cell,
                y + jump[0] * cell + baselineOffset,
                paint
            );
        }
    }

    private void drawGrid(Canvas canvas, float left, float top, float side, float cell) {
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(Math.max(0.7f, cell * 0.6f / 22f));
        paint.setColor(withOpacity(palette.border, 0.55f));
        for (int i = 0; i <= radius * 2 + 1; i++) {
            float offset = i * cell;
            canvas.drawLine(left + offset, top, left + offset, top + side, paint);
            canvas.drawLine(left, top + offset, left + side, top + offset, paint);
        }
    }

    private void drawToken(Canvas canvas, float x, float y, float cell) {
        float tokenRadius = cell * 0.42f;
        paint.setStyle(Paint.Style.FILL);
        paint.setStrokeWidth(Math.max(1f, cell * 1.2f / 22f));
        paint.setColor(palette.panel);
        canvas.drawCircle(x, y, tokenRadius, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setColor(palette.accent);
        canvas.drawCircle(x, y, tokenRadius, paint);

        paint.setStyle(Paint.Style.FILL);
        paint.setTextAlign(Paint.Align.CENTER);
        String label = glyph == null || glyph.isEmpty() ? "?" : glyph;
        int[] codePoints = new int[label.length()];
        int count = 0;
        for (int offset = 0; offset < label.length();) {
            int codePoint = Character.codePointAt(label, offset);
            codePoints[count++] = codePoint;
            offset += Character.charCount(codePoint);
        }
        paint.setTextSize(Math.min(cell * 0.55f, cell * 0.78f / (count * 0.92f)));
        paint.setColor(palette.text);
        Paint.FontMetrics metrics = paint.getFontMetrics();
        canvas.save();
        canvas.clipRect(x - tokenRadius, y - tokenRadius, x + tokenRadius, y + tokenRadius);
        float lineHeight = paint.getTextSize() * 0.92f;
        float start = y - ((count - 1) * lineHeight) / 2f;
        for (int i = 0; i < count; i++) {
            canvas.drawText(
                new String(Character.toChars(codePoints[i])),
                x,
                start + i * lineHeight - (metrics.ascent + metrics.descent) / 2f,
                paint
            );
        }
        canvas.restore();
    }

    private static int withOpacity(int color, float opacity) {
        int alpha = Math.round(((color >>> 24) & 0xFF) * opacity);
        return (color & 0x00FFFFFF) | (alpha << 24);
    }
}
