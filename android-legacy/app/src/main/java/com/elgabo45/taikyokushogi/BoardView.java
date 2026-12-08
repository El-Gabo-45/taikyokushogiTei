package com.elgabo45.taikyokushogi;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Shader;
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
 * Draws the same board/theme palette as the web renderer (wooden cells,
 * pentagon pieces, vertical kanji, promoted red ink, last-move/selection/legal
 * highlights) and maps taps and drags to engine coordinates. No WebView is
 * involved: every pixel is Android Canvas and every move goes through the JNI
 * router.
 */
public final class BoardView extends View {
    public interface Listener {
        /** A square was tapped. */
        void onSquareTapped(int row, int col);

        /** A piece was dragged from one square to another. */
        void onPieceDropped(int fromRow, int fromCol, int toRow, int toCol);
    }

    static final int BOARD = 36;
    private static final int NO_PROGRESS_DRAW_PLIES = 1000;
    private static final int MIN_ZOOM = 30;
    private static final int MAX_ZOOM = 300;

    private static final float MIN_CELL = 5f;
    private static final float MAX_CELL = 120f;

    private final Paint cellPaint = new Paint();
    private final Paint fillPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint gridPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint borderPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint inkPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint textPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path tokenPath = new Path();

    // The board is rasterised once into an offscreen bitmap. Replaying the
    // ~1,300 cells, ~400 gradient tokens and glyphs on every scroll frame is
    // far too much for the old GPUs these builds target, so only state or
    // option changes mark the cache dirty.
    private Bitmap boardBitmap;
    private Canvas boardCanvas;
    private boolean boardDirty = true;
    private Runnable recycleRunnable;
    private float cacheMargin = 20f;
    private float cacheScale = 1f;
    private final Paint bitmapPaint = new Paint(Paint.FILTER_BITMAP_FLAG);
    private final Rect cacheSrc = new Rect();
    private final RectF cacheDst = new RectF();
    private final Paint.FontMetrics fontMetrics = new Paint.FontMetrics();
    private Shader faceUpShader;
    private Shader faceDownShader;
    private float shaderCell = -1f;
    private int shaderLight;
    private int shaderDark;

    private Cell[][] cells = new Cell[BOARD][BOARD];
    private final List<MoveChoice> legal = new ArrayList<>();

    private BoardTheme theme = BoardTheme.resolve("auto");
    private boolean useKanji = true;
    private boolean showLegal = true;
    private boolean showCoords = true;
    private boolean dragMove = true;
    private boolean flipped;
    private boolean userZoomed;
    private float fitCell = 20f;
    private int zoomPercent = 100;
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
    private int downRow = -1;
    private int downCol = -1;
    private boolean moved;
    private boolean draggingPiece;
    private int hoverRow = -1;
    private int hoverCol = -1;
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
        setFocusable(true);
        cellPaint.setStyle(Paint.Style.FILL);
        fillPaint.setStyle(Paint.Style.FILL);
        gridPaint.setStyle(Paint.Style.STROKE);
        borderPaint.setStyle(Paint.Style.STROKE);
        inkPaint.setTextAlign(Paint.Align.CENTER);
        textPaint.setTextAlign(Paint.Align.CENTER);
    }

    /** Something that changes the rasterised board itself. */
    private void invalidateBoard() {
        boardDirty = true;
        invalidate();
    }

    /** Only hover/drag feedback changed; the cached board can be reused. */
    private void invalidateOverlay() {
        invalidate();
    }

    public void setListener(Listener listener) {
        this.listener = listener;
    }

    // ── Options ──────────────────────────────────────────────────────

    public void applyTheme(BoardTheme value) {
        if (value != null) theme = value;
        invalidateBoard();
    }

    public BoardTheme getTheme() {
        return theme;
    }

    public void setUseKanji(boolean value) {
        useKanji = value;
        invalidateBoard();
    }

    public void setShowLegal(boolean value) {
        showLegal = value;
        invalidateBoard();
    }

    public void setShowCoords(boolean value) {
        showCoords = value;
        invalidateBoard();
    }

    public void setDragMove(boolean value) {
        dragMove = value;
        invalidateBoard();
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
        hoverRow = -1;
        hoverCol = -1;
        legal.clear();
        invalidateBoard();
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
        invalidateBoard();
    }

    public void clearLastMove() {
        lastFromRow = -1;
        lastFromCol = -1;
        lastToRow = -1;
        lastToCol = -1;
        invalidateBoard();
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
        invalidateBoard();
    }

    public void setInspect(int row, int col) {
        inspectRow = row;
        inspectCol = col;
        invalidateBoard();
    }

    public void clearSelection() {
        selectedRow = -1;
        selectedCol = -1;
        inspectRow = -1;
        inspectCol = -1;
        legal.clear();
        invalidateBoard();
    }

    public void clearInspect() {
        inspectRow = -1;
        inspectCol = -1;
        invalidateBoard();
    }

    public void setLegalTargets(List<MoveChoice> moves) {
        legal.clear();
        if (moves != null) legal.addAll(moves);
        invalidateBoard();
    }

    public void toggleFlip() {
        flipped = !flipped;
        invalidateBoard();
    }

    public boolean isFlipped() {
        return flipped;
    }

    public void setFlipped(boolean value) {
        flipped = value;
        invalidateBoard();
    }

    // ── Zoom / pan ───────────────────────────────────────────────────

    /** Fit the entire 36×36 board inside the view and reset to 100%. */
    public void fit() {
        int size = Math.min(getWidth(), getHeight());
        if (size <= 0) return;
        fitCell = Math.max(MIN_CELL, Math.min(MAX_CELL, (size * 0.96f) / BOARD));
        zoomPercent = 100;
        cell = fitCell;
        panX = 0f;
        panY = 0f;
        userZoomed = false;
        invalidateBoard();
    }

    public void zoom(float factor) {
        setZoomPercent(Math.round(zoomPercent * factor));
    }

    public void setZoomPercent(int percent) {
        int next = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, percent));
        if (next == zoomPercent && userZoomed) return;
        zoomPercent = next;
        userZoomed = zoomPercent != 100;
        cell = Math.max(MIN_CELL, Math.min(MAX_CELL, fitCell * zoomPercent / 100f));
        clampPan();
        invalidateBoard();
    }

    public int getZoomPercent() {
        return zoomPercent;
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
        int size = Math.min(w, h);
        if (size <= 0) return;
        fitCell = Math.max(MIN_CELL, Math.min(MAX_CELL, (size * 0.96f) / BOARD));
        cell = Math.max(MIN_CELL, Math.min(MAX_CELL, fitCell * zoomPercent / 100f));
        if (!userZoomed) {
            panX = 0f;
            panY = 0f;
        } else {
            clampPan();
        }
        invalidateBoard();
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
                draggingPiece = false;
                int[] down = squareAt(downX, downY);
                downRow = down == null ? -1 : down[0];
                downCol = down == null ? -1 : down[1];
                hoverRow = downRow;
                hoverCol = downCol;
                // While zoomed the board pans itself; otherwise let the parent
                // ScrollView keep vertical scrolling.
                if (boardPixels() > getWidth() || boardPixels() > getHeight()) {
                    getParent().requestDisallowInterceptTouchEvent(true);
                }
                invalidateOverlay();
                return true;
            case MotionEvent.ACTION_MOVE: {
                float dx = event.getX() - lastX;
                float dy = event.getY() - lastY;
                float slop = getResources().getDisplayMetrics().density * 6f;
                if (Math.abs(event.getX() - downX) > slop ||
                    Math.abs(event.getY() - downY) > slop) {
                    moved = true;
                }
                int[] current = squareAt(event.getX(), event.getY());
                hoverRow = current == null ? -1 : current[0];
                hoverCol = current == null ? -1 : current[1];

                boolean zoomedOut = boardPixels() > getWidth() || boardPixels() > getHeight();
                boolean overPiece = downRow >= 0 && downCol >= 0
                    && pieceAt(downRow, downCol) != null;
                if (moved && dragMove && overPiece) {
                    draggingPiece = true;
                } else if (moved && zoomedOut && !draggingPiece) {
                    panX += dx;
                    panY += dy;
                    clampPan();
                }
                lastX = event.getX();
                lastY = event.getY();
                invalidateOverlay();
                return true;
            }
            case MotionEvent.ACTION_UP: {
                int[] up = squareAt(event.getX(), event.getY());
                if (draggingPiece && up != null && listener != null) {
                    if (up[0] != downRow || up[1] != downCol) {
                        listener.onPieceDropped(downRow, downCol, up[0], up[1]);
                    }
                } else if (!moved && up != null) {
                    performClick();
                    if (listener != null) listener.onSquareTapped(up[0], up[1]);
                }
                moved = false;
                draggingPiece = false;
                hoverRow = -1;
                hoverCol = -1;
                if (getParent() != null) {
                    getParent().requestDisallowInterceptTouchEvent(false);
                }
                invalidateOverlay();
                return true;
            }
            case MotionEvent.ACTION_CANCEL:
                moved = false;
                draggingPiece = false;
                hoverRow = -1;
                hoverCol = -1;
                if (getParent() != null) {
                    getParent().requestDisallowInterceptTouchEvent(false);
                }
                invalidateOverlay();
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

    private final int[] squareScratch = new int[2];

    /** Convert a view pixel to engine (row, col); `null` outside the board. */
    private int[] squareAt(float x, float y) {
        int viewCol = (int) Math.floor((x - originX()) / cell);
        int viewRow = (int) Math.floor((y - originY()) / cell);
        if (viewRow < 0 || viewRow >= BOARD || viewCol < 0 || viewCol >= BOARD) {
            return null;
        }
        squareScratch[0] = flipped ? BOARD - 1 - viewRow : viewRow;
        squareScratch[1] = flipped ? BOARD - 1 - viewCol : viewCol;
        return squareScratch;
    }

    // ── Drawing ──────────────────────────────────────────────────────

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        canvas.drawColor(theme.color("bg"));

        float board = boardPixels();
        if (board <= 0f) return;
        // Integer blit positions keep the 1:1 cached board crisp.
        float left = Math.round(originX());
        float top = Math.round(originY());

        ensureBoardCache(board);
        if (boardDirty) {
            renderBoard(boardCanvas, cacheMargin, cacheMargin, board);
            boardDirty = false;
        }

        if (cacheScale >= 1f) {
            canvas.drawBitmap(
                boardBitmap,
                left - cacheMargin,
                top - cacheMargin,
                bitmapPaint
            );
        } else {
            float size = board + cacheMargin * 2f;
            cacheSrc.set(0, 0, boardBitmap.getWidth(), boardBitmap.getHeight());
            cacheDst.set(
                left - cacheMargin,
                top - cacheMargin,
                left - cacheMargin + size,
                top - cacheMargin + size
            );
            canvas.drawBitmap(boardBitmap, cacheSrc, cacheDst, bitmapPaint);
        }

        drawLiveOverlays(canvas, left, top);
    }

    private void ensureBoardCache(float board) {
        float margin = Math.max(20f, cell * 0.7f);
        float size = board + margin * 2f;
        float scale = Math.min(1f, 2048f / size);
        int pixels = Math.max(1, Math.round(size * scale));
        if (
            boardBitmap != null &&
            boardBitmap.getWidth() == pixels &&
            boardBitmap.getHeight() == pixels &&
            cacheMargin == margin &&
            cacheScale == scale
        ) {
            return;
        }
        final Bitmap previous = boardBitmap;
        boardBitmap = Bitmap.createBitmap(pixels, pixels, Bitmap.Config.ARGB_8888);
        boardCanvas = new Canvas(boardBitmap);
        cacheMargin = margin;
        cacheScale = scale;
        boardDirty = true;
        if (previous != null) {
            // The previous frame's display list may still reference the old
            // bitmap on the render thread, so recycle it only after it has
            // certainly been swapped out.
            final Bitmap toRecycle = previous;
            recycleRunnable = new Runnable() {
                @Override public void run() {
                    if (boardBitmap != toRecycle && !toRecycle.isRecycled()) {
                        toRecycle.recycle();
                    }
                }
            };
            postDelayed(recycleRunnable, 250);
        }
    }

    private void renderBoard(Canvas canvas, float left, float top, float board) {
        canvas.save();
        if (cacheScale < 1f) canvas.scale(cacheScale, cacheScale);
        canvas.drawColor(theme.color("bg"));

        int boardLight = theme.color("boardLight");
        int boardDark = theme.color("boardDark");
        if (theme.boardStyle == BoardTheme.BOARD_CONTRAST) {
            boardDark = BoardTheme.mix(boardDark, 0xFF000000, 0.22f);
        }
        boolean plain = theme.boardStyle == BoardTheme.BOARD_PLAIN;

        // Cells.
        cellPaint.setStyle(Paint.Style.FILL);
        if (plain) {
            cellPaint.setColor(boardLight);
            canvas.drawRect(left, top, left + board, top + board, cellPaint);
        }
        final int lastFromVr = lastFromRow >= 0 ? viewRow(lastFromRow) : -1;
        final int lastFromVc = lastFromCol >= 0 ? viewCol(lastFromCol) : -1;
        final int lastToVr = lastToRow >= 0 ? viewRow(lastToRow) : -1;
        final int lastToVc = lastToCol >= 0 ? viewCol(lastToCol) : -1;
        for (int vr = 0; vr < BOARD; vr++) {
            final float topY = top + vr * cell;
            final float botY = topY + cell;
            for (int vc = 0; vc < BOARD; vc++) {
                final float leftX = left + vc * cell;
                final float rightX = leftX + cell;
                if (!plain) {
                    cellPaint.setColor((vr + vc) % 2 == 0 ? boardLight : boardDark);
                    canvas.drawRect(leftX, topY, rightX, botY, cellPaint);
                }
                if ((vr == lastFromVr && vc == lastFromVc) || (vr == lastToVr && vc == lastToVc)) {
                    fillPaint.setColor(theme.color("lastMove"));
                    canvas.drawRect(leftX, topY, rightX, botY, fillPaint);
                }
            }
        }

        // Legal destinations.
        if (showLegal) {
            for (MoveChoice move : legal) {
                boolean capture = pieceAt(move.toRow, move.toCol) != null;
                float x = left + viewCol(move.toCol) * cell;
                float y = top + viewRow(move.toRow) * cell;
                if (capture) {
                    fillPaint.setColor(theme.color("legalCapture"));
                    canvas.drawRect(x, y, x + cell, y + cell, fillPaint);
                } else {
                    fillPaint.setColor(theme.color("legalEmpty"));
                    canvas.drawCircle(
                        x + cell / 2f,
                        y + cell / 2f,
                        Math.max(2f, cell * 0.18f),
                        fillPaint
                    );
                }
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
                    fillPaint.setColor(theme.color("select"));
                    canvas.drawRect(
                        x + 2,
                        y + 2,
                        x + cell - 2,
                        y + cell - 2,
                        fillPaint
                    );
                }
                drawToken(canvas, x, y, piece);
                if (inspectRow == r && inspectCol == c) {
                    borderPaint.setColor(theme.color("inspect"));
                    borderPaint.setStrokeWidth(2f);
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
        gridPaint.setColor(theme.color("grid"));
        gridPaint.setStrokeWidth(Math.max(0.6f, cell * 0.022f));
        for (int i = 0; i <= BOARD; i++) {
            float p = i * cell;
            canvas.drawLine(left + p, top, left + p, top + board, gridPaint);
            canvas.drawLine(left, top + p, left + board, top + p, gridPaint);
        }

        // Coordinates at every sixth rank/file (and the last one).
        if (showCoords && cell >= 10f) {
            textPaint.setColor(theme.color("coord"));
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
            textPaint.setColor(theme.color("select"));
            textPaint.setFakeBoldText(true);
            textPaint.setTextSize(Math.max(12f, cell * 0.7f));
            textPaint.setTextAlign(Paint.Align.CENTER);
            drawCentered(canvas, overlayLabel, left + board / 2f, mid);
            textPaint.setFakeBoldText(false);
        }

        canvas.restore();
    }

    /** Hover and drag feedback sit above the cached board so they stay cheap. */
    private void drawLiveOverlays(Canvas canvas, float left, float top) {
        if (
            hoverRow >= 0 && hoverCol >= 0 &&
            selectedRow < 0 && !draggingPiece &&
            pieceAt(hoverRow, hoverCol) != null
        ) {
            float x = left + viewCol(hoverCol) * cell;
            float y = top + viewRow(hoverRow) * cell;
            fillPaint.setShader(null);
            fillPaint.setColor(theme.color("hover"));
            canvas.drawRect(x, y, x + cell, y + cell, fillPaint);
        }

        if (draggingPiece && hoverRow >= 0 && hoverCol >= 0) {
            float x = left + viewCol(hoverCol) * cell;
            float y = top + viewRow(hoverRow) * cell;
            borderPaint.setColor(theme.color("select"));
            borderPaint.setStrokeWidth(Math.max(1.5f, cell * 0.1f));
            canvas.drawRect(x + 1, y + 1, x + cell - 1, y + cell - 1, borderPaint);
            Cell source = pieceAt(downRow, downCol);
            if (source != null) {
                fillPaint.setShader(null);
                fillPaint.setColor(0x66FFFFFF);
                canvas.drawRect(x, y, x + cell, y + cell, fillPaint);
            }
        }
    }

    private void drawCentered(Canvas canvas, String text, float x, float y) {
        textPaint.getFontMetrics(fontMetrics);
        canvas.drawText(
            text,
            x,
            y - (fontMetrics.ascent + fontMetrics.descent) / 2f,
            textPaint
        );
    }

    private int viewRow(int row) {
        return flipped ? BOARD - 1 - row : row;
    }

    private int viewCol(int col) {
        return flipped ? BOARD - 1 - col : col;
    }

    /** Wooden pentagon + vertically stacked kanji (web `drawToken`). */
    private void drawToken(Canvas canvas, float x, float y, Cell piece) {
        float pad = Math.max(1f, Math.round(cell * 0.04f));
        float size = cell - pad * 2f;
        float cx = pad + size / 2f;
        float cy = pad + size / 2f;
        boolean faceDown = piece.color == 1;
        int style = theme.pieceStyle;

        tokenPath.reset();
        if (faceDown) {
            tokenPath.moveTo(pad + size * 0.14f, pad);
            tokenPath.lineTo(pad + size * 0.86f, pad);
            tokenPath.lineTo(pad + size, pad + size * 0.785f);
            tokenPath.lineTo(cx, pad + size);
            tokenPath.lineTo(pad, pad + size * 0.785f);
        } else {
            tokenPath.moveTo(cx, pad);
            tokenPath.lineTo(pad + size, pad + size * 0.215f);
            tokenPath.lineTo(pad + size * 0.86f, pad + size);
            tokenPath.lineTo(pad + size * 0.14f, pad + size);
            tokenPath.lineTo(pad, pad + size * 0.215f);
        }
        tokenPath.close();

        canvas.save();
        canvas.translate(x, y);

        int light = theme.color("pieceLight");
        int dark = theme.color("pieceDark");
        if (style == BoardTheme.PIECE_FLAT) {
            fillPaint.setShader(null);
            fillPaint.setColor(faceDown ? dark : light);
        } else if (style == BoardTheme.PIECE_OUTLINE) {
            fillPaint.setShader(null);
            fillPaint.setColor(theme.color("bg"));
        } else {
            fillPaint.setShader(gradientShader(faceDown, light, dark, pad, size));
            fillPaint.setColor(faceDown ? dark : light);
        }
        canvas.drawPath(tokenPath, fillPaint);
        fillPaint.setShader(null);

        borderPaint.setColor(theme.color("pieceBorder"));
        borderPaint.setStrokeWidth(Math.max(
            0.7f,
            cell * (style == BoardTheme.PIECE_OUTLINE ? 0.07f : 0.025f)
        ));
        canvas.drawPath(tokenPath, borderPaint);

        String abbrev = piece.piece;
        boolean promoted = abbrev.startsWith("+");
        String symbol = useKanji
            ? PieceGlyphs.kanji(promoted ? abbrev.substring(1) : abbrev)
            : abbrev;
        int length = symbol.codePointCount(0, symbol.length());
        if (length > 0) {
            float font = Math.min(
                size * 0.72f,
                (size * 0.78f) / (length * 0.92f)
            );
            inkPaint.setTextSize(Math.max(2f, font));
            inkPaint.setColor(theme.color(promoted ? "promotedInk" : "pieceInk"));
            inkPaint.setTextAlign(Paint.Align.CENTER);
            inkPaint.getFontMetrics(fontMetrics);
            float baseline = -(fontMetrics.ascent + fontMetrics.descent) / 2f;

            canvas.save();
            canvas.translate(cx, cy);
            if (faceDown) canvas.rotate(180f);
            float line = font * 0.92f;
            float start = -((length - 1) * line) / 2f;
            int index = 0;
            int offset = 0;
            while (offset < symbol.length()) {
                int next = offset + Character.charCount(symbol.codePointAt(offset));
                canvas.drawText(
                    symbol,
                    offset,
                    next,
                    0f,
                    start + index * line + baseline,
                    inkPaint
                );
                offset = next;
                index++;
            }
            canvas.restore();
        }

        canvas.restore();
    }

    /**
     * Reuse one gradient per face colour: creating a LinearGradient for each
     * of the ~400 tokens on every render was a major source of jank.
     */
    private Shader gradientShader(
        boolean faceDown,
        int light,
        int dark,
        float pad,
        float size
    ) {
        if (shaderCell != cell || shaderLight != light || shaderDark != dark) {
            faceUpShader = new LinearGradient(
                pad,
                pad,
                pad + size,
                pad + size,
                light,
                dark,
                Shader.TileMode.CLAMP
            );
            faceDownShader = new LinearGradient(
                pad,
                pad,
                pad + size,
                pad + size,
                dark,
                light,
                Shader.TileMode.CLAMP
            );
            shaderCell = cell;
            shaderLight = light;
            shaderDark = dark;
        }
        return faceDown ? faceDownShader : faceUpShader;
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
