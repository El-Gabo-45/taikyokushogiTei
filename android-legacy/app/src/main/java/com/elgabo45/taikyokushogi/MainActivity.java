package com.elgabo45.taikyokushogi;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.widget.Button;
import android.widget.ProgressBar;
import android.widget.TextView;

import com.elgabo45.taikyokushogi.bridge.NativeBridge;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Native Android interface for Taikyoku Shogi.
 *
 * This is a real Android UI (custom Canvas board + native widgets), not a
 * WebView. It calls the same Rust router as the web frontend through the JNI
 * `NativeBridge`, so the rules, legal-move generation, evaluation, repetition
 * detection and AI search are the exact engine ones.
 */
public final class MainActivity extends Activity implements BoardView.Listener {
    private static final String TAG = "TaikyokuNative";
    private static final int AI_DEPTH = 3;
    private static final long AI_TIME_MS = 30_000L;
    private static final int MOVE_LOG_LIMIT = 120;
    private static final int NO_PROGRESS_DRAW_PLIES = 1000;

    // One process-wide engine thread: every JNI call is serialised even across
    // activity recreation (rotation), so the shared router state is never
    // touched by two requests at once.
    private static final ExecutorService ENGINE = Executors.newSingleThreadExecutor();

    private final Handler ui = new Handler(Looper.getMainLooper());
    private final List<Button> buttons = new ArrayList<>();
    private final List<MoveChoice> legalTargets = new ArrayList<>();

    private BoardView boardView;
    private TextView badgeView;
    private TextView statusView;
    private TextView infoView;
    private TextView selectionView;
    private TextView messageView;
    private TextView moveLogView;
    private ProgressBar progressView;

    private boolean engineReady;
    private String engineError;
    private JSONObject state;
    private JSONObject engineInfo;
    private JSONObject lastSearch;
    private int sideToMove;
    private boolean busy;
    private int selectedRow = -1;
    private int selectedCol = -1;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setContentView(R.layout.activity_main);
        bindViews();
        wireButtons();

        boardView.setListener(this);
        badgeView.setText("NATIVE");
        setBusy(true);
        showMessage("Starting the Rust engine…", false);

        ENGINE.execute(new Runnable() {
            @Override public void run() {
                initializeEngine();
            }
        });
    }

    private void bindViews() {
        boardView = (BoardView) findViewById(R.id.board);
        badgeView = (TextView) findViewById(R.id.engine_badge);
        statusView = (TextView) findViewById(R.id.status);
        infoView = (TextView) findViewById(R.id.info);
        selectionView = (TextView) findViewById(R.id.selection);
        messageView = (TextView) findViewById(R.id.message);
        moveLogView = (TextView) findViewById(R.id.move_log);
        progressView = (ProgressBar) findViewById(R.id.progress);
    }

    private void wireButtons() {
        addButton(R.id.new_game, new Runnable() {
            @Override public void run() { newGame(); }
        });
        addButton(R.id.undo, new Runnable() {
            @Override public void run() { undo(); }
        });
        addButton(R.id.redo, new Runnable() {
            @Override public void run() { redo(); }
        });
        addButton(R.id.ai_move, new Runnable() {
            @Override public void run() { aiMove(); }
        });
        addButton(R.id.flip, new Runnable() {
            @Override public void run() { boardView.toggleFlip(); }
        });
        addButton(R.id.fit, new Runnable() {
            @Override public void run() { boardView.fit(); }
        });
        addButton(R.id.zoom_out, new Runnable() {
            @Override public void run() { boardView.zoom(0.8f); }
        });
        addButton(R.id.zoom_in, new Runnable() {
            @Override public void run() { boardView.zoom(1.25f); }
        });
    }

    private void addButton(int id, final Runnable action) {
        Button button = (Button) findViewById(id);
        buttons.add(button);
        button.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                if (busy) return;
                action.run();
            }
        });
    }

    // ── Engine lifecycle ─────────────────────────────────────────────

    private void initializeEngine() {
        boolean ready;
        String failure = null;
        try {
            ready = NativeBridge.initialize();
        } catch (Throwable error) {
            ready = false;
            failure = describe(error);
        }
        final boolean initialized = ready;
        final String error = failure;
        ui.post(new Runnable() {
            @Override public void run() {
                if (isFinishing() || isDestroyed()) return;
                engineReady = initialized;
                engineError = error;
                if (!initialized) {
                    badgeView.setText("ENGINE ERROR");
                    setBusy(false);
                    showMessage(
                        "The native Rust engine could not start" +
                        (error == null ? "." : ": " + error),
                        true
                    );
                    return;
                }
                badgeView.setText("NATIVE");
                loadEngineInfo();
                loadState();
            }
        });
    }

    private void loadEngineInfo() {
        request("GET", "/api/engine-info", "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) return;
                engineInfo = body;
                updatePanels();
            }
        });
    }

    private void loadState() {
        setBusy(true);
        showMessage("Loading position…", false);
        request("GET", "/api/state", "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    setBusy(false);
                    showMessage(error, true);
                    return;
                }
                applyBoard(body, null);
            }
        });
    }

    // ── Engine requests ──────────────────────────────────────────────

    private interface Callback {
        void done(JSONObject body, String error);
    }

    /**
     * Run one router request on the single engine thread. Keeping a single
     * thread serialises board mutations (the router state is shared) and keeps
     * AI searches from blocking the UI thread.
     */
    private void request(
        final String method,
        final String path,
        final String body,
        final Callback callback
    ) {
        ENGINE.execute(new Runnable() {
            @Override public void run() {
                JSONObject payload = null;
                String failure = null;
                if (!engineReady) {
                    failure = engineError == null
                        ? "The native engine is not initialized"
                        : engineError;
                } else {
                    try {
                        String raw = NativeBridge.request(
                            method,
                            path,
                            body == null ? "" : body
                        );
                        JSONObject envelope = new JSONObject(raw);
                        payload = envelope.optJSONObject("body");
                        if (!envelope.optBoolean("ok", false)) {
                            String message = payload == null
                                ? null
                                : payload.optString("error", null);
                            if (message == null || message.isEmpty()) {
                                message = envelope.optString("error", null);
                            }
                            failure = message == null || message.isEmpty()
                                ? "HTTP " + envelope.optInt("status", 0)
                                : message;
                        }
                        if (payload == null) payload = new JSONObject();
                    } catch (Throwable error) {
                        failure = describe(error);
                    }
                }
                final JSONObject result = payload;
                final String error = failure;
                ui.post(new Runnable() {
                    @Override public void run() {
                        if (isFinishing() || isDestroyed()) return;
                        callback.done(result, error);
                    }
                });
            }
        });
    }

    // ── Game actions ─────────────────────────────────────────────────

    private void newGame() {
        setBusy(true);
        showMessage("Starting a new game…", false);
        request("POST", "/api/new-game", "{}", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    setBusy(false);
                    showMessage(error, true);
                    return;
                }
                lastSearch = null;
                loadState();
            }
        });
    }

    private void undo() {
        setBusy(true);
        showMessage("Undoing one move…", false);
        request("POST", "/api/undo", "{\"plies\":1}", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    setBusy(false);
                    showMessage(error, true);
                    return;
                }
                if (!body.optBoolean("ok", false)) {
                    setBusy(false);
                    showMessage(body.optString("error", "Nothing to undo"), true);
                    return;
                }
                lastSearch = null;
                JSONObject next = body.optJSONObject("board");
                if (next != null) applyBoard(next, null);
                else loadState();
            }
        });
    }

    private void redo() {
        setBusy(true);
        showMessage("Redoing one move…", false);
        request("POST", "/api/forward", "{\"plies\":1}", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    setBusy(false);
                    showMessage(error, true);
                    return;
                }
                if (!body.optBoolean("ok", false)) {
                    setBusy(false);
                    showMessage(body.optString("error", "Nothing to redo"), true);
                    return;
                }
                lastSearch = null;
                JSONObject next = body.optJSONObject("board");
                if (next != null) applyBoard(next, null);
                else loadState();
            }
        });
    }

    private void aiMove() {
        JSONObject body = new JSONObject();
        try {
            body.put("depth", AI_DEPTH);
            body.put("time_limit", AI_TIME_MS);
        } catch (Exception error) {
            showMessage(describe(error), true);
            return;
        }
        setBusy(true);
        showMessage("AI is thinking (depth " + AI_DEPTH + ")…", false);
        request("POST", "/api/ai-move", body.toString(), new Callback() {
            @Override public void done(JSONObject response, String error) {
                if (error != null) {
                    setBusy(false);
                    showMessage(error, true);
                    loadState();
                    return;
                }
                JSONObject search = response.optJSONObject("search");
                if (search != null) lastSearch = search;
                if (!response.optBoolean("ok", false)) {
                    setBusy(false);
                    showMessage(
                        response.optString("error", "No AI move available"),
                        true
                    );
                    loadState();
                    return;
                }
                JSONObject next = response.optJSONObject("board");
                if (next != null) {
                    applyBoard(next, response.optJSONObject("last_move"));
                } else {
                    loadState();
                }
            }
        });
    }

    // ── Board interaction ────────────────────────────────────────────

    @Override
    public void onSquareTapped(int row, int col) {
        if (busy || state == null) return;
        BoardView.Cell cell = boardView.pieceAt(row, col);

        if (boardView.isGameOver()) {
            if (cell != null) inspect(cell, row, col);
            else selectionView.setText("Game over · press New game to play again.");
            return;
        }

        if (selectedRow >= 0) {
            List<MoveChoice> matches = new ArrayList<>();
            for (MoveChoice move : legalTargets) {
                if (move.toRow == row && move.toCol == col) matches.add(move);
            }
            if (!matches.isEmpty()) {
                chooseTarget(matches);
                return;
            }
            if (cell != null && cell.color == sideToMove) {
                select(row, col, cell);
                return;
            }
            clearSelection();
            if (cell != null) inspect(cell, row, col);
            else selectionView.setText("Empty square (" + row + ", " + col + ")");
            return;
        }

        if (cell == null) {
            boardView.setInspect(-1, -1);
            selectionView.setText("Empty square (" + row + ", " + col + ")");
            return;
        }
        inspect(cell, row, col);
        if (cell.color == sideToMove) select(row, col, cell);
    }

    private void select(final int row, final int col, final BoardView.Cell cell) {
        selectedRow = row;
        selectedCol = col;
        legalTargets.clear();
        boardView.setSelection(row, col);
        boardView.setLegalTargets(legalTargets);
        selectionView.setText(describe(cell) + " · loading moves…");

        request("GET", "/api/moves?r=" + row + "&c=" + col, "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (selectedRow != row || selectedCol != col) return;
                if (error != null) {
                    selectionView.setText(describe(cell) + " · " + error);
                    return;
                }
                legalTargets.clear();
                JSONArray moves = body.optJSONArray("moves");
                if (moves != null) {
                    for (int i = 0; i < moves.length(); i++) {
                        JSONObject move = moves.optJSONObject(i);
                        if (move != null) legalTargets.add(MoveChoice.fromJson(move));
                    }
                }
                boardView.setLegalTargets(legalTargets);
                selectionView.setText(
                    describe(cell) + " · " + legalTargets.size() + " legal move(s)"
                );
            }
        });
    }

    private void inspect(BoardView.Cell cell, int row, int col) {
        boardView.setInspect(row, col);
        selectionView.setText(
            describe(cell) + " at (" + row + ", " + col + ")"
        );
    }

    private void clearSelection() {
        selectedRow = -1;
        selectedCol = -1;
        legalTargets.clear();
        boardView.clearSelection();
    }

    /** Resolve promotion/igui ambiguity, then play the chosen move. */
    private void chooseTarget(List<MoveChoice> matches) {
        if (matches.size() == 1) {
            play(matches.get(0));
            return;
        }

        boolean hasPromotion = false;
        boolean hasPlain = false;
        for (MoveChoice move : matches) {
            if (move.promotion) hasPromotion = true;
            else hasPlain = true;
        }
        if (matches.size() == 2 && hasPromotion && hasPlain) {
            new AlertDialog.Builder(this)
                .setTitle("Promote this piece?")
                .setMessage("The move to this square can promote.")
                .setPositiveButton("Promote", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        play(firstMatching(matches, true));
                    }
                })
                .setNegativeButton("Do not promote", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        play(firstMatching(matches, false));
                    }
                })
                .show();
            return;
        }

        String[] labels = new String[matches.size()];
        for (int i = 0; i < matches.size(); i++) {
            labels[i] = matches.get(i).describe();
        }
        final List<MoveChoice> options = new ArrayList<>(matches);
        new AlertDialog.Builder(this)
            .setTitle("Choose a move")
            .setItems(labels, new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    play(options.get(which));
                }
            })
            .show();
    }

    private MoveChoice firstMatching(List<MoveChoice> matches, boolean promotion) {
        for (MoveChoice move : matches) {
            if (move.promotion == promotion) return move;
        }
        return matches.isEmpty() ? null : matches.get(0);
    }

    private void play(MoveChoice move) {
        if (move == null || selectedRow < 0) return;
        final int fromRow = selectedRow;
        final int fromCol = selectedCol;
        clearSelection();
        setBusy(true);
        showMessage("Applying move…", false);

        JSONObject body = new JSONObject();
        try {
            body.put("from", new JSONArray().put(fromRow).put(fromCol));
            body.put("to", new JSONArray().put(move.toRow).put(move.toCol));
            body.put("promotion", move.promotion);
            if (move.midSq >= 0) body.put("mid_sq", move.midSq);
            else body.put("mid_sq", JSONObject.NULL);
        } catch (Exception error) {
            setBusy(false);
            showMessage(describe(error), true);
            return;
        }

        request("POST", "/api/move", body.toString(), new Callback() {
            @Override public void done(JSONObject response, String error) {
                if (error != null) {
                    setBusy(false);
                    showMessage(error, true);
                    loadState();
                    return;
                }
                if (!response.optBoolean("ok", false)) {
                    setBusy(false);
                    showMessage(
                        response.optString("error", "Illegal move"),
                        true
                    );
                    loadState();
                    return;
                }
                JSONObject next = response.optJSONObject("board");
                if (next != null) {
                    applyBoard(next, response.optJSONObject("last_move"));
                } else {
                    loadState();
                }
            }
        });
    }

    // ── Rendering the panels ─────────────────────────────────────────

    private void applyBoard(JSONObject boardState, JSONObject lastMove) {
        if (boardState == null) {
            setBusy(false);
            showMessage("The engine returned an empty position.", true);
            return;
        }
        state = boardState;
        sideToMove = boardState.optInt("side_to_move", 0);
        boardView.applyState(boardState);
        if (lastMove != null) boardView.setLastMove(lastMove);
        else boardView.clearLastMove();
        clearSelection();
        updatePanels();
        setBusy(false);
        showMessage("Ready", false);
    }

    private void updatePanels() {
        if (state == null) return;
        int black = state.optInt("black_pieces", 0);
        int white = state.optInt("white_pieces", 0);
        boolean over = state.optBoolean("game_over", false);

        if (over) {
            statusView.setText("Game over · " + resultLabel() + drawSuffix());
        } else {
            statusView.setText(
                (sideToMove == 0 ? "Black" : "White") + " to move · " +
                black + " vs " + white + " pieces · move " +
                state.optInt("move_number", 0)
            );
        }

        infoView.setText(buildInfo(black, white));
        moveLogView.setText(buildMoveLog());
        if (selectedRow < 0) {
            selectionView.setText("Tap a piece to see its legal moves.");
        }
    }

    private String buildInfo(int black, int white) {
        StringBuilder out = new StringBuilder();
        out.append("Turn ")
            .append(sideToMove == 0 ? "Black" : "White")
            .append(" · move ")
            .append(state.optInt("move_number", 0))
            .append('\n');
        out.append("Pieces ")
            .append(black)
            .append(" / ")
            .append(white)
            .append(" · material ")
            .append(state.optInt("material_score", 0))
            .append(" · eval ")
            .append(state.optInt("eval_score", 0))
            .append('\n');
        out.append("No progress ")
            .append(state.optInt("no_progress_plies", 0))
            .append(" / ")
            .append(NO_PROGRESS_DRAW_PLIES)
            .append(" · repetition ")
            .append(state.optInt("repetition_count", 0))
            .append(" / ")
            .append(state.optInt("repetition_limit", 3))
            .append('\n');

        if (engineInfo != null) {
            out.append("Backend ")
                .append(engineInfo.optString("eval_backend", "—"))
                .append(" · hash ")
                .append(engineInfo.optInt("hash_mb", 0))
                .append(" MB · ")
                .append(engineInfo.optInt("piece_types", 0))
                .append(" piece types\n");
            out.append("Engine ")
                .append(engineInfo.optString("name", "Taikyoku Shogi Tei"))
                .append(' ')
                .append(engineInfo.optString("version", ""));
            JSONArray techniques = engineInfo.optJSONArray("search_techniques");
            if (techniques != null) {
                out.append(" · ").append(techniques.length()).append(" techniques");
            }
            out.append('\n');
        }

        out.append("Search d")
            .append(lastSearch == null ? "—" : lastSearch.optInt("depth", 0))
            .append(" · score ")
            .append(lastSearch == null ? "—" : lastSearch.optInt("score", 0))
            .append(" · nodes ")
            .append(lastSearch == null ? "—" : lastSearch.optLong("nodes", 0))
            .append(" · ")
            .append(lastSearch == null ? "—" : lastSearch.optLong("time_ms", 0))
            .append(" ms");
        return out.toString();
    }

    private String buildMoveLog() {
        JSONArray log = state.optJSONArray("move_log");
        if (log == null || log.length() == 0) return "No moves yet";
        int start = Math.max(0, log.length() - MOVE_LOG_LIMIT);
        StringBuilder out = new StringBuilder();
        if (start > 0) {
            out.append("… ").append(start).append(" earlier move(s)\n");
        }
        for (int i = start; i < log.length(); i++) {
            if (i > start) out.append('\n');
            out.append(log.optString(i, ""));
        }
        return out.toString();
    }

    private String resultLabel() {
        String result = state.optString("game_result", "");
        if ("black_wins".equals(result)) return "Black wins";
        if ("white_wins".equals(result)) return "White wins";
        if ("draw".equals(result)) return "Draw";
        return "Finished";
    }

    private String drawSuffix() {
        if (!"draw".equals(state.optString("game_result", ""))) return "";
        if (state.optBoolean("repetition_reached", false)) return " (repetition)";
        if (state.optInt("no_progress_plies", 0) >= NO_PROGRESS_DRAW_PLIES) {
            return " (no progress)";
        }
        return "";
    }

    // ── UI helpers ───────────────────────────────────────────────────

    private static String describe(BoardView.Cell cell) {
        String name = cell.name.isEmpty() ? cell.piece : cell.name;
        StringBuilder out = new StringBuilder();
        out.append(name).append(" (").append(cell.piece).append(") · ");
        out.append(cell.color == 0 ? "Black" : "White");
        if (cell.royal) out.append(" · royal");
        out.append(" · value ").append(cell.value);
        return out.toString();
    }

    private void setBusy(boolean value) {
        busy = value;
        progressView.setVisibility(value ? View.VISIBLE : View.GONE);
        for (Button button : buttons) button.setEnabled(!value);
    }

    private void showMessage(String text, boolean error) {
        messageView.setTextColor(error ? 0xFFD9534F : 0xFF8A8FA8);
        messageView.setText(text == null ? "" : text);
    }

    private static String describe(Throwable error) {
        String message = error.getMessage();
        return error.getClass().getSimpleName() +
            (message == null ? "" : ": " + message);
    }

    @Override
    protected void onDestroy() {
        if (boardView != null) boardView.setListener(null);
        super.onDestroy();
    }
}
