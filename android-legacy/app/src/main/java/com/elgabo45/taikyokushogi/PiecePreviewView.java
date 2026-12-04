package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;
import android.util.AttributeSet;
import android.view.View;

/** Enlarged theme-aware piece token shown in the inspector. */
public final class PiecePreviewView extends View {
    private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint border = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint ink = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path token = new Path();
    private BoardTheme theme = BoardTheme.resolve("auto");
    private String abbrev;
    private int side;

    public PiecePreviewView(Context context, AttributeSet attrs) {
        super(context, attrs);
    }

    void setPiece(String value, int color) {
        abbrev = value;
        side = color;
        invalidate();
    }

    void setPalette(BoardTheme value) {
        theme = value;
        invalidate();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float size = Math.min(getWidth(), getHeight());
        if (size <= 0f) return;
        if (abbrev == null || abbrev.isEmpty()) {
            ink.setColor(theme.color("coord"));
            ink.setTextSize(size * 0.3f);
            ink.setTextAlign(Paint.Align.CENTER);
            Paint.FontMetrics metrics = ink.getFontMetrics();
            drawCentered(
                canvas,
                "—",
                getWidth() / 2f,
                getHeight() / 2f - (metrics.ascent + metrics.descent) / 2f
            );
            return;
        }

        float left = (getWidth() - size) / 2f;
        float top = (getHeight() - size) / 2f;
        float pad = size * 0.06f;
        float pieceSize = size - pad * 2f;
        float centerX = left + size / 2f;
        float centerY = top + size / 2f;
        boolean faceDown = side == 1;
        boolean promoted = abbrev.startsWith("+");

        token.reset();
        if (faceDown) {
            token.moveTo(left + pad + pieceSize * 0.14f, top + pad);
            token.lineTo(left + pad + pieceSize * 0.86f, top + pad);
            token.lineTo(left + pad + pieceSize, top + pad + pieceSize * 0.785f);
            token.lineTo(centerX, top + pad + pieceSize);
            token.lineTo(left + pad, top + pad + pieceSize * 0.785f);
        } else {
            token.moveTo(centerX, top + pad);
            token.lineTo(left + pad + pieceSize, top + pad + pieceSize * 0.215f);
            token.lineTo(left + pad + pieceSize * 0.86f, top + pad + pieceSize);
            token.lineTo(left + pad + pieceSize * 0.14f, top + pad + pieceSize);
            token.lineTo(left + pad, top + pad + pieceSize * 0.215f);
        }
        token.close();

        if (theme.pieceStyle == BoardTheme.PIECE_OUTLINE) {
            fill.setShader(null);
            fill.setColor(theme.color("bg"));
        } else if (theme.pieceStyle == BoardTheme.PIECE_FLAT) {
            fill.setShader(null);
            fill.setColor(theme.color(faceDown ? "pieceDark" : "pieceLight"));
        } else {
            fill.setShader(new LinearGradient(
                left + pad,
                top + pad,
                left + pad + pieceSize,
                top + pad + pieceSize,
                theme.color(faceDown ? "pieceDark" : "pieceLight"),
                theme.color(faceDown ? "pieceLight" : "pieceDark"),
                Shader.TileMode.CLAMP
            ));
        }
        fill.setStyle(Paint.Style.FILL);
        canvas.drawPath(token, fill);
        fill.setShader(null);

        border.setStyle(Paint.Style.STROKE);
        border.setColor(theme.color("pieceBorder"));
        border.setStrokeWidth(Math.max(1f, size * (
            theme.pieceStyle == BoardTheme.PIECE_OUTLINE ? 0.07f : 0.025f
        )));
        canvas.drawPath(token, border);

        String base = promoted ? abbrev.substring(1) : abbrev;
        String glyph = PieceGlyphs.kanji(base);
        if (glyph.isEmpty()) glyph = abbrev;
        int[] codePoints = new int[glyph.length()];
        int count = 0;
        for (int offset = 0; offset < glyph.length();) {
            int codePoint = Character.codePointAt(glyph, offset);
            codePoints[count++] = codePoint;
            offset += Character.charCount(codePoint);
        }
        if (count == 0) return;
        float fontSize = Math.min(size * 0.54f, size * 0.74f / (count * 0.92f));
        ink.setColor(theme.color(promoted ? "promotedInk" : "pieceInk"));
        ink.setTextSize(fontSize);
        ink.setTextAlign(Paint.Align.CENTER);
        Paint.FontMetrics metrics = ink.getFontMetrics();
        float lineHeight = fontSize * 0.92f;
        float first = centerY - (count - 1) * lineHeight / 2f;
        canvas.save();
        if (faceDown) {
            canvas.rotate(180f, centerX, centerY);
        }
        for (int i = 0; i < count; i++) {
            drawCentered(
                canvas,
                new String(Character.toChars(codePoints[i])),
                centerX,
                first + i * lineHeight - (metrics.ascent + metrics.descent) / 2f
            );
        }
        canvas.restore();
    }

    private void drawCentered(Canvas canvas, String text, float x, float baseline) {
        canvas.drawText(text, x, baseline, ink);
    }
}
