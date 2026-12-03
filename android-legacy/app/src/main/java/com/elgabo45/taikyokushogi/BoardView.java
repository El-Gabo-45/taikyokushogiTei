package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.util.AttributeSet;
import android.view.MotionEvent;
import android.view.View;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * Native 36×36 Taikyoku Shogi board.
 *
 * Draws the exact board/theme palette used by the web frontend (wooden cells,
 * pentagon pieces, vertical kanji, promoted red ink, last-move/selection/legal
 * highlights) and maps taps to engine coordinates. No WebView is involved:
 * every pixel is Android Canvas and every move goes through the JNI router.
 */
public final class BoardView extends View {
    public interface Listener {
        void onSquareTapped(int row, int col);
    }

    static final int BOARD = 36;
    private static final int NO_PROGRESS_DRAW_PLIES = 1000;

    // Web dark theme (web/src/game/themes.ts BASE_COLORS).
    private static final int COLOR_VIEW_BG = 0xFF0A0A1A;
    private static final int COLOR_BOARD_LIGHT = 0xFFD8B87A;
    private static final int COLOR_BOARD_DARK = 0xFFD1AE6D;
    private static final int COLOR_GRID = 0xA6000000;
    private static final int COLOR_PIECE_LIGHT = 0xFFDDD190;
    private static final int COLOR_PIECE_DARK = 0xFFD3AE5F;
    private static final int COLOR_PIECE_INK = 0xFF000000;
    private static final int COLOR_PROMOTED_INK = 0xFFB40100;
    private static final int COLOR_PIECE_BORDER = 0xFF000000;
    private static final int COLOR_SELECT = 0xFFFFD700;
    private static final int COLOR_LEGAL_EMPTY = 0x8C5CB85C;
    private static final int COLOR_LEGAL_CAPTURE = 0x8CD9534F;
    private static final int COLOR_LAST_MOVE = 0x734A90D9;
    private static final int COLOR_INSPECT = 0xFF4AD9D9;
    private static final int COLOR_COORD = 0xFF888888;

    private static final float MIN_CELL = 6f;
    private static final float MAX_CELL = 84f;

    private final Paint cellPaint = new Paint();
    private final Paint fillPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint gridPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint borderPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint inkPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint textPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path tokenPath = new Path();

    private Cell[][] cells = new Cell[BOARD][BOARD];
    private final List<MoveChoice> legal = new ArrayList<>();

    private boolean flipped;
    private boolean fitPending = true;
    private boolean userZoomed;
    private float cell = 20f;
    private float panX;
    private float panY;

    private int selectedRow = -1;
    private int selectedCol = -1;
    private int inspectRow = -1;
    private int inspectCol = -1;
    private int lastFromRow = -1;
    private int lastFromCol = -1;
    private int lastToRow = -1;
    private int lastToCol = -1;

    private boolean gameOver;
    private String overlayLabel = "";

    private float downX;
    private float downY;
    private float lastX;
    private float lastY;
    private boolean moved;
    private Listener listener;

    public BoardView(Context context) {
        super(context);
        init();
    }

    public BoardView(Context context, AttributeSet attrs) {
        super(context, attrs);
        init();
    }

    public BoardView(Context context, AttributeSet attrs, int defStyleAttr) {
        super(context, attrs, defStyleAttr);
        init();
    }

    private void init() {
        setBackgroundColor(COLOR_VIEW_BG);
        setFocusable(true);
        cellPaint.setStyle(Paint.Style.FILL);
        fillPaint.setStyle(Paint.Style.FILL);
        gridPaint.setStyle(Paint.Style.STROKE);
        borderPaint.setStyle(Paint.Style.STROKE);
        inkPaint.setTextAlign(Paint.Align.CENTER);
        textPaint.setTextAlign(Paint.Align.CENTER);
    }

    public void setListener(Listener listener) {
        this.listener = listener;
    }

    // ── State ────────────────────────────────────────────────────────

    /** Replace the whole position from `GET /api/state` (or a move response). */
    public void applyState(JSONObject state) {
        Cell[][] next = new Cell[BOARD][BOARD];
        JSONArray rows = state.optJSONArray("board");
        if (rows != null) {
            for (int r = 0; r < BOARD && r < rows.length(); r++) {
                JSONArray row = rows.optJSONArray(r);
                if (row == null) continue;
                for (int c = 0; c < BOARD && c < row.length(); c++) {
                    JSONObject value = row.optJSONObject(c);
                    if (value == null) continue;
                    next[r][c] = new Cell(
                        value.optString("piece", "?"),
                        value.optInt("color", 0),
                        value.optString("name", ""),
                        value.optInt("value", 0),
                        value.optBoolean("is_royal", false)
                    );
                }
            }
        }
        cells = next;

        gameOver = state.optBoolean("game_over", false);
        String result = state.optString("game_result", "");
        int noProgress = state.optInt("no_progress_plies", 0);
        boolean repetition = state.optBoolean("repetition_reached", false);
        overlayLabel = overlayLabel(result, noProgress, repetition);
        selectedRow = -1;
        selectedCol = -1;
        inspectRow = -1;
        inspectCol = -1;
        legal.clear();
        invalidate();
    }

    private static String overlayLabel(
        String result,
        int noProgress,
        boolean repetition
    ) {
        if ("draw".equals(result)) {
            if (repetition) return "DRAW · REPETITION";
            if (noProgress >= NO_PROGRESS_DRAW_PLIES) return "DRAW · NO PROGRESS";
            return "DRAW";
        }
        if ("black_wins".equals(result)) return "BLACK WINS";
        if ("white_wins".equals(result)) return "WHITE WINS";
        return "GAME OVER";
    }

    public void setLastMove(JSONObject move) {
        JSONArray from = move == null ? null : move.optJSONArray("from");
        JSONArray to = move == null ? null : move.optJSONArray("to");
        if (from == null || to == null) {
            clearLastMove();
            return;
        }
        lastFromRow = from.optInt(0, -1);
        lastFromCol = from.optInt(1, -1);
        lastToRow = to.optInt(0, -1);
        lastToCol = to.optInt(1, -1);
        invalidate();
    }

    public void clearLastMove() {
        lastFromRow = -1;
        lastFromCol = -1;
        lastToRow = -1;
        lastToCol = -1;
        invalidate();
    }

    public Cell pieceAt(int row, int col) {
        if (row < 0 || col < 0 || row >= BOARD || col >= BOARD) return null;
        return cells[row][col];
    }

    public boolean isGameOver() {
        return gameOver;
    }

    public void setSelection(int row, int col) {
        selectedRow = row;
        selectedCol = col;
        inspectRow = row;
        inspectCol = col;
        invalidate();
    }

    public void setInspect(int row, int col) {
        inspectRow = row;
        inspectCol = col;
        invalidate();
    }

    public void clearSelection() {
        selectedRow = -1;
        selectedCol = -1;
        inspectRow = -1;
        inspectCol = -1;
        legal.clear();
        invalidate();
    }

    public void setLegalTargets(List<MoveChoice> moves) {
        legal.clear();
        if (moves != null) legal.addAll(moves);
        invalidate();
    }

    public void toggleFlip() {
        flipped = !flipped;
        invalidate();
    }

    public boolean isFlipped() {
        return flipped;
    }

    // ── Zoom / pan ───────────────────────────────────────────────────

    /** Fit the entire 36×36 board inside the view (phones default to this). */
    public void fit() {
        int size = Math.min(getWidth(), getHeight());
        if (size <= 0) {
            fitPending = true;
            return;
        }
        cell = Math.max(MIN_CELL, Math.min(MAX_CELL, (size * 0.96f) / BOARD));
        panX = 0f;
        panY = 0f;
        userZoomed = false;
        fitPending = false;
        invalidate();
    }

    public void zoom(float factor) {
        if (getWidth() <= 0 || getHeight() <= 0) return;
        float next = Math.max(MIN_CELL, Math.min(MAX_CELL, cell * factor));
        if (Math.abs(next - cell) < 0.01f) return;
        cell = next;
        panX = 0f;
        panY = 0f;
        userZoomed = true;
        invalidate();
    }

    private float boardPixels() {
        return cell * BOARD;
    }

    private float originX() {
        return (getWidth() - boardPixels()) / 2f + panX;
    }

    private float originY() {
        return (getHeight() - boardPixels()) / 2f + panY;
    }

    private void clampPan() {
        float overflowX = Math.max(0f, boardPixels() - getWidth());
        float overflowY = Math.max(0f, boardPixels() - getHeight());
        float halfX = overflowX / 2f;
        float halfY = overflowY / 2f;
        panX = Math.max(-halfX, Math.min(halfX, panX));
        panY = Math.max(-halfY, Math.min(halfY, panY));
    }

    @Override
    protected void onSizeChanged(int w, int h, int oldW, int oldH) {
        super.onSizeChanged(w, h, oldW, oldH);
        if (fitPending || !userZoomed) fit();
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        int width = MeasureSpec.getSize(widthMeasureSpec);
        int height = MeasureSpec.getSize(heightMeasureSpec);
        int heightMode = MeasureSpec.getMode(heightMeasureSpec);
        int size = heightMode == MeasureSpec.UNSPECIFIED
            ? width
            : Math.min(width, height);
        setMeasuredDimension(width, size);
    }

    // ── Touch ────────────────────────────────────────────────────────

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downX = event.getX();
                downY = event.getY();
                lastX = downX;
                lastY = downY;
                moved = false;
                // While zoomed the board pans itself; otherwise let the parent
                // ScrollView keep vertical scrolling.
                if (boardPixels() > getWidth() || boardPixels() > getHeight()) {
                    getParent().requestDisallowInterceptTouchEvent(true);
                }
                return true;
            case MotionEvent.ACTION_MOVE: {
                float dx = event.getX() - lastX;
                float dy = event.getY() - lastY;
                float slop = getResources().getDisplayMetrics().density * 6f;
                if (Math.abs(event.getX() - downX) > slop ||
                    Math.abs(event.getY() - downY) > slop) {
                    moved = true;
                }
                if (moved && (boardPixels() > getWidth() || boardPixels() > getHeight())) {
                    panX += dx;
                    panY += dy;
                    clampPan();
                    invalidate();
                }
                lastX = event.getX();
                lastY = event.getY();
                return true;
            }
            case MotionEvent.ACTION_UP:
                if (!moved) {
                    int[] square = squareAt(event.getX(), event.getY());
                    if (square != null) {
                        performClick();
                        if (listener != null) {
                            listener.onSquareTapped(square[0], square[1]);
                        }
                    }
                }
                moved = false;
                if (getParent() != null) {
                    getParent().requestDisallowInterceptTouchEvent(false);
                }
                return true;
            case MotionEvent.ACTION_CANCEL:
                moved = false;
                if (getParent() != null) {
                    getParent().requestDisallowInterceptTouchEvent(false);
                }
                return true;
            default:
                return super.onTouchEvent(event);
        }
    }

    @Override
    public boolean performClick() {
        super.performClick();
        return true;
    }

    /** Convert a view pixel to engine (row, col); `null` outside the board. */
    private int[] squareAt(float x, float y) {
        int viewCol = (int) Math.floor((x - originX()) / cell);
        int viewRow = (int) Math.floor((y - originY()) / cell);
        if (viewRow < 0 || viewRow >= BOARD || viewCol < 0 || viewCol >= BOARD) {
            return null;
        }
        int row = flipped ? BOARD - 1 - viewRow : viewRow;
        int col = flipped ? BOARD - 1 - viewCol : viewCol;
        return new int[] { row, col };
    }

    // ── Drawing ──────────────────────────────────────────────────────

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        canvas.drawColor(COLOR_VIEW_BG);

        float board = boardPixels();
        float left = originX();
        float top = originY();

        // Cells.
        cellPaint.setStyle(Paint.Style.FILL);
        for (int r = 0; r < BOARD; r++) {
            for (int c = 0; c < BOARD; c++) {
                cellPaint.setColor((r + c) % 2 == 0 ? COLOR_BOARD_LIGHT : COLOR_BOARD_DARK);
                canvas.drawRect(
                    left + c * cell,
                    top + r * cell,
                    left + (c + 1) * cell,
                    top + (r + 1) * cell,
                    cellPaint
                );
            }
        }

        // Last move.
        fillPaint.setColor(COLOR_LAST_MOVE);
        drawSquare(canvas, lastFromRow, lastFromCol);
        drawSquare(canvas, lastToRow, lastToCol);

        // Legal destinations.
        for (MoveChoice move : legal) {
            boolean capture = pieceAt(move.toRow, move.toCol) != null;
            float x = left + viewCol(move.toCol) * cell;
            float y = top + viewRow(move.toRow) * cell;
            if (capture) {
                fillPaint.setColor(COLOR_LEGAL_CAPTURE);
                canvas.drawRect(x, y, x + cell, y + cell, fillPaint);
            } else {
                fillPaint.setColor(COLOR_LEGAL_EMPTY);
                canvas.drawCircle(
                    x + cell / 2f,
                    y + cell / 2f,
                    Math.max(2f, cell * 0.18f),
                    fillPaint
                );
            }
        }

        // Pieces.
        for (int r = 0; r < BOARD; r++) {
            for (int c = 0; c < BOARD; c++) {
                Cell piece = cells[r][c];
                if (piece == null) continue;
                float x = left + viewCol(c) * cell;
                float y = top + viewRow(r) * cell;

                if (selectedRow == r && selectedCol == c) {
                    fillPaint.setColor(COLOR_SELECT);
                    canvas.drawRect(
                        x + 1,
                        y + 1,
                        x + cell - 1,
                        y + cell - 1,
                        fillPaint
                    );
                }
                drawToken(canvas, x, y, piece);
                if (inspectRow == r && inspectCol == c) {
                    borderPaint.setColor(COLOR_INSPECT);
                    borderPaint.setStrokeWidth(Math.max(1.5f, cell * 0.09f));
                    canvas.drawRect(
                        x + 1,
                        y + 1,
                        x + cell - 1,
                        y + cell - 1,
                        borderPaint
                    );
                }
            }
        }

        // Grid over the pieces, like the web renderer.
        gridPaint.setColor(COLOR_GRID);
        gridPaint.setStrokeWidth(Math.max(0.6f, cell * 0.022f));
        for (int i = 0; i <= BOARD; i++) {
            float p = i * cell;
            canvas.drawLine(left + p, top, left + p, top + board, gridPaint);
            canvas.drawLine(left, top + p, left + board, top + p, gridPaint);
        }

        // Coordinates at every sixth rank/file (and the last one).
        if (cell >= 12f) {
            textPaint.setColor(COLOR_COORD);
            textPaint.setTextSize(Math.max(7f, cell * 0.42f));
            for (int i = 0; i < BOARD; i++) {
                if ((i + 1) % 6 != 0 && i != BOARD - 1) continue;
                String label = String.valueOf(flipped ? i + 1 : BOARD - i);
                float x = left + i * cell + cell / 2f;
                float y = top + i * cell + cell / 2f;
                textPaint.setTextAlign(Paint.Align.RIGHT);
                drawCentered(canvas, label, left - 3f, y);
                textPaint.setTextAlign(Paint.Align.LEFT);
                drawCentered(canvas, label, left + board + 3f, y);
                textPaint.setTextAlign(Paint.Align.CENTER);
                drawCentered(canvas, label, x, top - 3f);
                drawCentered(canvas, label, x, top + board + cell * 0.3f);
            }
        }

        // Game-over banner.
        if (gameOver) {
            fillPaint.setColor(0x8C0A0A1A);
            float mid = top + board / 2f;
            float half = Math.max(cell * 1.2f, 18f);
            canvas.drawRect(left, mid - half, left + board, mid + half, fillPaint);
            textPaint.setColor(COLOR_SELECT);
            textPaint.setFakeBoldText(true);
            textPaint.setTextSize(Math.max(12f, cell * 0.7f));
            textPaint.setTextAlign(Paint.Align.CENTER);
            drawCentered(canvas, overlayLabel, left + board / 2f, mid);
            textPaint.setFakeBoldText(false);
        }
    }

    private void drawCentered(Canvas canvas, String text, float x, float y) {
        Paint.FontMetrics metrics = textPaint.getFontMetrics();
        canvas.drawText(
            text,
            x,
            y - (metrics.ascent + metrics.descent) / 2f,
            textPaint
        );
    }

    private void drawSquare(Canvas canvas, int row, int col) {
        if (row < 0 || col < 0 || row >= BOARD || col >= BOARD) return;
        float x = originX() + viewCol(col) * cell;
        float y = originY() + viewRow(row) * cell;
        canvas.drawRect(x, y, x + cell, y + cell, fillPaint);
    }

    private int viewRow(int row) {
        return flipped ? BOARD - 1 - row : row;
    }

    private int viewCol(int col) {
        return flipped ? BOARD - 1 - col : col;
    }

    /** Wooden pentagon + vertically stacked kanji (web `drawToken`). */
    private void drawToken(Canvas canvas, float x, float y, Cell piece) {
        float pad = Math.max(1f, cell * 0.04f);
        float size = cell - pad * 2f;
        float left = x + pad;
        float top = y + pad;
        float cx = left + size / 2f;
        boolean faceDown = piece.color == 1;

        tokenPath.reset();
        if (faceDown) {
            tokenPath.moveTo(left + size * 0.14f, top);
            tokenPath.lineTo(left + size * 0.86f, top);
            tokenPath.lineTo(left + size, top + size * 0.785f);
            tokenPath.lineTo(cx, top + size);
            tokenPath.lineTo(left, top + size * 0.785f);
        } else {
            tokenPath.moveTo(cx, top);
            tokenPath.lineTo(left + size, top + size * 0.215f);
            tokenPath.lineTo(left + size * 0.86f, top + size);
            tokenPath.lineTo(left + size * 0.14f, top + size);
            tokenPath.lineTo(left, top + size * 0.215f);
        }
        tokenPath.close();

        fillPaint.setColor(faceDown ? COLOR_PIECE_DARK : COLOR_PIECE_LIGHT);
        canvas.drawPath(tokenPath, fillPaint);
        borderPaint.setColor(COLOR_PIECE_BORDER);
        borderPaint.setStrokeWidth(Math.max(0.7f, cell * 0.025f));
        canvas.drawPath(tokenPath, borderPaint);

        String abbrev = piece.piece;
        boolean promoted = abbrev.startsWith("+");
        String symbol = PieceGlyphs.kanji(
            promoted ? abbrev.substring(1) : abbrev
        );
        int length = symbol.codePointCount(0, symbol.length());
        if (length == 0) return;

        float font = Math.min(
            size * 0.72f,
            (size * 0.78f) / (length * 0.92f)
        );
        inkPaint.setTextSize(Math.max(2f, font));
        inkPaint.setColor(promoted ? COLOR_PROMOTED_INK : COLOR_PIECE_INK);
        inkPaint.setTextAlign(Paint.Align.CENTER);
        Paint.FontMetrics metrics = inkPaint.getFontMetrics();
        float baseline = -(metrics.ascent + metrics.descent) / 2f;

        canvas.save();
        canvas.translate(cx, top + size / 2f);
        if (faceDown) canvas.rotate(180f);
        float line = font * 0.92f;
        float start = -((length - 1) * line) / 2f;
        int index = 0;
        int offset = 0;
        while (offset < symbol.length()) {
            int codePoint = symbol.codePointAt(offset);
            String glyph = new String(Character.toChars(codePoint));
            canvas.drawText(
                glyph,
                0f,
                start + index * line + baseline,
                inkPaint
            );
            offset += Character.charCount(codePoint);
            index++;
        }
        canvas.restore();
    }

    /** Immutable piece data from `/api/state`. */
    static final class Cell {
        final String piece;
        final int color;
        final String name;
        final int value;
        final boolean royal;

        Cell(String piece, int color, String name, int value, boolean royal) {
            this.piece = piece;
            this.color = color;
            this.name = name;
            this.value = value;
            this.royal = royal;
        }

        String side() {
            return color == 0 ? "Black" : "White";
        }

        boolean promoted() {
            return piece.startsWith("+");
        }
    }
}
