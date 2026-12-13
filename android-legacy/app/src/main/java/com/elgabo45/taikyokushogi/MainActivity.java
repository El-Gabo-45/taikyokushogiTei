package com.elgabo45.taikyokushogi;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.Editable;
import android.text.InputType;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.TextPaint;
import android.text.TextWatcher;
import android.text.method.LinkMovementMethod;
import android.text.style.ClickableSpan;
import android.util.Log;
import android.util.TypedValue;
import android.view.View;
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.Spinner;
import android.widget.TextView;
import android.widget.Toast;

import com.elgabo45.taikyokushogi.bridge.NativeBridge;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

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
    private static final String PREFS = "taikyokushogi-native";
    private static final String RELEASE_API =
        "https://api.github.com/repos/El-Gabo-45/taikyokushogiTei/releases/latest";
    private static final String RELEASE_PAGE =
        "https://github.com/El-Gabo-45/taikyokushogiTei/releases/latest";
    private static final String DISMISSED_UPDATE_KEY = "dismissed_update_version";
    private static final String[] MODES = {
        "human_vs_random", "human_vs_ai", "random_vs_random", "ai_vs_ai"
    };
    private static final String[] CONTROLLERS = { "human", "ai", "random" };
    private static final int AI_DELAY_MS = 120;
    private static final int ANALYSIS_TIME_MS = 3_000;
    private static final int AI_TIME_MS = 30_000;
    private static final int MOVE_LOG_LIMIT = 120;
    private static final int NO_PROGRESS_DRAW_PLIES = 1000;
    private static final int REQ_THEME_FILE = 1001;
    private static final int REQ_EXPORT_FILE = 1002;

    // One process-wide engine thread: every JNI call is serialised even across
    // activity recreation (rotation), so the shared router state is never
    // touched by two requests at once.
    private static final ExecutorService ENGINE = Executors.newSingleThreadExecutor();
    private static final ExecutorService UPDATE_CHECKER =
        Executors.newSingleThreadExecutor();

    private final Handler ui = new Handler(Looper.getMainLooper());
    private final List<Button> buttons = new ArrayList<>();
    private final List<MoveChoice> legalTargets = new ArrayList<>();

    // ── Views ────────────────────────────────────────────────────────
    private ScrollView mainScroll;
    private BoardView boardView;
    private EvalBarView evalBarView;
    private ScoreChartView scoreChartView;
    private TextView badgeView;
    private TextView statusView;
    private TextView messageView;
    private UpdateNoticeView updateNoticeView;
    private TextView statusMsgView;
    private TextView moveLogView;
    private ProgressBar progressView;

    private TextView infoTurn;
    private TextView infoMove;
    private TextView infoPieces;
    private TextView infoMaterial;
    private TextView infoEval;
    private TextView infoProgress;
    private TextView infoRepetition;

    private TextView engineVersion;
    private TextView engineBackend;
    private TextView engineHash;
    private TextView enginePieces;
    private TextView engineTechniques;
    private TextView searchDepth;
    private TextView searchScore;
    private TextView searchNodes;
    private TextView searchTime;

    private EditText piecesFilter;
    private ListView piecesList;

    private PiecePreviewView inspectPreview;
    private TextView inspectTitle;
    private TextView inspectName;
    private TextView inspectAbbrev;
    private TextView inspectValue;
    private TextView inspectPromotes;
    private TextView inspectPromotedFrom;
    private TextView inspectBetza;
    private TextView inspectTags;
    private TextView inspectHint;
    private TextView inspectMovement;
    private MovementDiagramView inspectDiagram;

    private TextView searchTreeView;

    private TextView analysisStatusView;
    private TextView analysisPvView;
    private TextView analysisCandidatesView;
    private EditText analysisDepth;
    private EditText analysisLines;
    private EditText analysisCpu;

    private TextView reviewPlyView;
    private SeekBar reviewSlider;
    private EditText reviewGoto;

    private Spinner modeSelect;
    private Spinner colorSelect;
    private Spinner aiDepthSelect;
    private TextView colorLabelView;
    private TextView depthLabelView;
    private Button themeSelect;
    private View themeSwatch;
    private Spinner boardStyleSelect;
    private Spinner pieceStyleSelect;
    private Spinner blackController;
    private Spinner whiteController;
    private EditText blackDepth;
    private EditText whiteDepth;

    private SeekBar zoomRange;
    private TextView zoomLabel;

    private Button startGameButton;
    private Button autoButton;
    private Button kanjiButton;
    private Button legalButton;
    private Button coordsButton;
    private Button dragButton;
    private Button evalBarButton;
    private Button evalSideButton;
    private Button analysisStartButton;
    private Button analysisStopButton;

    private EditText tsfenBox;
    private EditText gamesFilter;
    private EditText gamesName;
    private ListView gamesList;

    private EditText perftDepth;
    private EditText analyzeDepth;
    private TextView toolOutput;
    private TextView themeMessage;

    // ── Settings ─────────────────────────────────────────────────────
    private SharedPreferences prefs;
    private String mode = "human_vs_ai";
    private int humanColor = 0;
    private int aiDepth = 3;
    private boolean useKanji = true;
    private boolean flip = false;
    private boolean showEvalBar = true;
    private boolean showLegal = true;
    private boolean showCoords = true;
    private boolean dragMove = true;
    private String evalSide = "right";
    private int zoomPercent = 100;
    private String themeId = "auto";
    private boolean useControllers = false;
    private String[] controllers = { "human", "ai" };
    private int[] controllerDepth = { 2, 2 };

    // ── Runtime state ────────────────────────────────────────────────
    private volatile boolean engineReady;
    private volatile String engineError;
    private JSONObject state;
    private JSONObject engineInfo;
    private JSONObject lastSearch;
    private JSONArray lastRootMoves;
    private JSONObject lastPv;
    private int sideToMove;
    private boolean busy;
    private int selectedRow = -1;
    private int selectedCol = -1;
    private int timelineLen;
    private boolean autoPlay;
    private boolean autoScheduled;
    /** Set for navigation actions that must not trigger an AI reply. */
    private boolean skipAutoMove;
    private boolean startAfterReset;
    private boolean analysisActive;
    private int analysisGeneration;
    private boolean syncingMode;
    private boolean syncingPlayers;
    private boolean syncingStyle;
    private boolean updatingReview;

    private BoardTheme currentTheme;
    private PageTheme pageTheme;
    private boolean baseLight;
    private final List<BoardTheme> customThemes = new ArrayList<>();
    private List<String> themeIds = new ArrayList<>();
    private List<BoardTheme> themeList = new ArrayList<>();
    private String inspectedAbbrev;
    private int inspectSide;

    private JSONArray allPieces = new JSONArray();
    private final List<JSONObject> filteredPieces = new ArrayList<>();
    private final List<String> pieceLabels = new ArrayList<>();
    private String pieceFilter = "";
    private final java.util.Map<String, JSONObject> pieceByAbbrev =
        new java.util.HashMap<>();

    private JSONArray games = new JSONArray();
    private final List<Integer> gameFilterIndexes = new ArrayList<>();
    private final List<String> gameLabels = new ArrayList<>();
    private int selectedGamePosition = -1;

    private String pendingExportName;
    private String pendingExportMime;
    private String pendingExportContent;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        applyBaseTheme();
        setContentView(R.layout.activity_main);
        bindViews();
        loadPrefs();
        currentTheme = resolveTheme(themeId);
        refreshThemeControls();
        setupSpinners();
        wireButtons();
        setupTextWatchers();
        applyBoardOptions();
        applyActiveTheme();
        updateToggleLabels();
        updateStateButtons();
        loadGames();
        refreshGames();
        refreshPiecesList();
        syncEnginePanel();

        boardView.setListener(this);
        badgeView.setText("NATIVE");
        if (savedInstanceState == null) {
            mainScroll.post(new Runnable() {
                @Override public void run() {
                    mainScroll.scrollTo(0, 0);
                }
            });
        }
        setBusy(true);
        showMessage("Starting the Rust engine…", false);
        checkForUpdate();

        ENGINE.execute(new Runnable() {
            @Override public void run() {
                initializeEngine();
            }
        });
    }

    private void checkForUpdate() {
        UPDATE_CHECKER.execute(new Runnable() {
            @Override public void run() {
                HttpURLConnection connection = null;
                try {
                    connection = (HttpURLConnection) new URL(RELEASE_API).openConnection();
                    connection.setRequestMethod("GET");
                    connection.setRequestProperty("Accept", "application/vnd.github+json");
                    connection.setRequestProperty(
                        "User-Agent", "TaikyokuShogiTei/" + BuildConfig.VERSION_NAME);
                    connection.setConnectTimeout(8_000);
                    connection.setReadTimeout(8_000);
                    int responseCode = connection.getResponseCode();
                    if (responseCode != HttpURLConnection.HTTP_OK) {
                        throw new IOException(
                            "GitHub release check returned HTTP " + responseCode);
                    }

                    StringBuilder body = new StringBuilder();
                    try (BufferedReader reader = new BufferedReader(new InputStreamReader(
                            connection.getInputStream(), StandardCharsets.UTF_8))) {
                        String line;
                        while ((line = reader.readLine()) != null) {
                            body.append(line);
                        }
                    }
                    String latestVersion =
                        new JSONObject(body.toString()).optString("tag_name", "");
                    if (!UpdateNoticeView.isNewerVersion(
                            BuildConfig.VERSION_NAME, latestVersion)) {
                        return;
                    }

                    ui.post(new Runnable() {
                        @Override public void run() {
                            if (isFinishing() || isDestroyed()) return;
                            if (latestVersion.equals(
                                    prefs.getString(DISMISSED_UPDATE_KEY, null))) {
                                return;
                            }
                            updateNoticeView.showUpdate(
                                latestVersion,
                                new View.OnClickListener() {
                                    @Override public void onClick(View view) {
                                        openReleasePage();
                                    }
                                },
                                new View.OnClickListener() {
                                    @Override public void onClick(View view) {
                                        prefs.edit()
                                            .putString(DISMISSED_UPDATE_KEY, latestVersion)
                                            .apply();
                                        updateNoticeView.hideNotice();
                                    }
                                });
                        }
                    });
                } catch (IOException | JSONException error) {
                    Log.w(TAG, "Update check could not complete", error);
                } finally {
                    if (connection != null) connection.disconnect();
                }
            }
        });
    }

    private void openReleasePage() {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(RELEASE_PAGE)));
        } catch (ActivityNotFoundException error) {
            Log.e(TAG, "No activity can open the release page", error);
            Toast.makeText(this, R.string.update_open_failed, Toast.LENGTH_LONG).show();
        }
    }

    /**
     * Choose the Holo dark/light base before inflation so platform widgets
     * (spinners, edit boxes, dialogs) match a web theme's light or dark page.
     * PageTheme then repaints the exact palette after the views exist.
     */
    private void applyBaseTheme() {
        String savedId = prefs.getString("theme", "auto");
        loadCustomThemes();
        BoardTheme saved = resolveTheme(savedId);
        pageTheme = PageTheme.resolve(saved.scheme, this);
        baseLight = pageTheme.light;
        setTheme(baseLight ? R.style.AppTheme_Light : R.style.AppTheme);
    }

    private void bindViews() {
        mainScroll = (ScrollView) findViewById(R.id.main_scroll);
        boardView = (BoardView) findViewById(R.id.board);
        evalBarView = (EvalBarView) findViewById(R.id.eval_bar_view);
        scoreChartView = (ScoreChartView) findViewById(R.id.score_chart);
        badgeView = (TextView) findViewById(R.id.engine_badge);
        statusView = (TextView) findViewById(R.id.status);
        messageView = (TextView) findViewById(R.id.message);
        updateNoticeView = (UpdateNoticeView) findViewById(R.id.update_notice);
        statusMsgView = (TextView) findViewById(R.id.status_msg);
        moveLogView = (TextView) findViewById(R.id.move_log);
        progressView = (ProgressBar) findViewById(R.id.progress);

        infoTurn = (TextView) findViewById(R.id.info_turn);
        infoMove = (TextView) findViewById(R.id.info_move);
        infoPieces = (TextView) findViewById(R.id.info_pieces);
        infoMaterial = (TextView) findViewById(R.id.info_material);
        infoEval = (TextView) findViewById(R.id.info_eval);
        infoProgress = (TextView) findViewById(R.id.info_progress);
        infoRepetition = (TextView) findViewById(R.id.info_repetition);

        engineVersion = (TextView) findViewById(R.id.engine_version);
        engineVersion.setText(BuildConfig.VERSION_NAME);
        engineBackend = (TextView) findViewById(R.id.engine_backend);
        engineHash = (TextView) findViewById(R.id.engine_hash);
        enginePieces = (TextView) findViewById(R.id.engine_pieces);
        engineTechniques = (TextView) findViewById(R.id.engine_techniques);
        searchDepth = (TextView) findViewById(R.id.search_depth);
        searchScore = (TextView) findViewById(R.id.search_score);
        searchNodes = (TextView) findViewById(R.id.search_nodes);
        searchTime = (TextView) findViewById(R.id.search_time);

        piecesFilter = (EditText) findViewById(R.id.pieces_filter);
        piecesList = (ListView) findViewById(R.id.pieces_list);
        // AbsListView forces focusableInTouchMode on in its constructor, which
        // would let the list steal focus and drag the ScrollView down to it.
        piecesList.setFocusable(false);
        piecesList.setFocusableInTouchMode(false);

        inspectPreview = (PiecePreviewView) findViewById(R.id.inspect_preview);
        inspectTitle = (TextView) findViewById(R.id.inspect_title);
        inspectName = (TextView) findViewById(R.id.inspect_name);
        inspectAbbrev = (TextView) findViewById(R.id.inspect_abbrev);
        inspectValue = (TextView) findViewById(R.id.inspect_value);
        inspectPromotes = (TextView) findViewById(R.id.inspect_promotes);
        inspectPromotedFrom = (TextView) findViewById(R.id.inspect_promoted_from);
        inspectBetza = (TextView) findViewById(R.id.inspect_betza);
        inspectTags = (TextView) findViewById(R.id.inspect_tags);
        inspectHint = (TextView) findViewById(R.id.inspect_hint);
        inspectMovement = (TextView) findViewById(R.id.inspect_movement);
        inspectDiagram = (MovementDiagramView) findViewById(R.id.inspect_diagram);

        searchTreeView = (TextView) findViewById(R.id.search_tree);

        analysisStatusView = (TextView) findViewById(R.id.analysis_status);
        analysisPvView = (TextView) findViewById(R.id.analysis_pv);
        analysisCandidatesView = (TextView) findViewById(R.id.analysis_candidates);
        analysisDepth = (EditText) findViewById(R.id.analysis_depth);
        analysisLines = (EditText) findViewById(R.id.analysis_lines);
        analysisCpu = (EditText) findViewById(R.id.analysis_cpu);

        reviewPlyView = (TextView) findViewById(R.id.review_ply);
        reviewSlider = (SeekBar) findViewById(R.id.review_slider);
        reviewGoto = (EditText) findViewById(R.id.review_goto);

        modeSelect = (Spinner) findViewById(R.id.mode_select);
        colorSelect = (Spinner) findViewById(R.id.color_select);
        aiDepthSelect = (Spinner) findViewById(R.id.ai_depth);
        colorLabelView = (TextView) findViewById(R.id.color_label_view);
        depthLabelView = (TextView) findViewById(R.id.depth_label_view);
        themeSelect = (Button) findViewById(R.id.theme_select);
        themeSwatch = findViewById(R.id.theme_swatch);
        boardStyleSelect = (Spinner) findViewById(R.id.board_style_select);
        pieceStyleSelect = (Spinner) findViewById(R.id.piece_style_select);
        blackController = (Spinner) findViewById(R.id.black_controller);
        whiteController = (Spinner) findViewById(R.id.white_controller);
        blackDepth = (EditText) findViewById(R.id.black_depth);
        whiteDepth = (EditText) findViewById(R.id.white_depth);

        zoomRange = (SeekBar) findViewById(R.id.zoom_range);
        zoomLabel = (TextView) findViewById(R.id.zoom_label);

        startGameButton = (Button) findViewById(R.id.start_game);
        autoButton = (Button) findViewById(R.id.auto);
        kanjiButton = (Button) findViewById(R.id.kanji);
        legalButton = (Button) findViewById(R.id.legal);
        coordsButton = (Button) findViewById(R.id.coords);
        dragButton = (Button) findViewById(R.id.drag);
        evalBarButton = (Button) findViewById(R.id.eval_bar);
        evalSideButton = (Button) findViewById(R.id.eval_side);
        analysisStartButton = (Button) findViewById(R.id.analysis_start);
        analysisStopButton = (Button) findViewById(R.id.analysis_stop);

        tsfenBox = (EditText) findViewById(R.id.tsfen_box);
        gamesFilter = (EditText) findViewById(R.id.games_filter);
        gamesName = (EditText) findViewById(R.id.games_name);
        gamesList = (ListView) findViewById(R.id.games_list);
        gamesList.setFocusable(false);
        gamesList.setFocusableInTouchMode(false);

        perftDepth = (EditText) findViewById(R.id.perft_depth);
        analyzeDepth = (EditText) findViewById(R.id.analyze_depth);
        toolOutput = (TextView) findViewById(R.id.engine_tool_output);
        themeMessage = (TextView) findViewById(R.id.theme_message);
    }

    // ── Preferences ──────────────────────────────────────────────────

    private void loadPrefs() {
        mode = prefs.getString("mode", mode);
        humanColor = prefs.getInt("human_color", humanColor);
        aiDepth = prefs.getInt("ai_depth", aiDepth);
        useKanji = prefs.getBoolean("use_kanji", useKanji);
        flip = prefs.getBoolean("flip", flip);
        showEvalBar = prefs.getBoolean("show_eval_bar", showEvalBar);
        showLegal = prefs.getBoolean("show_legal", showLegal);
        showCoords = prefs.getBoolean("show_coords", showCoords);
        dragMove = prefs.getBoolean("drag_move", dragMove);
        evalSide = prefs.getString("eval_side", evalSide);
        zoomPercent = prefs.getInt("zoom", zoomPercent);
        themeId = prefs.getString("theme", themeId);
        useControllers = prefs.getBoolean("use_controllers", useControllers);

        String savedControllers = prefs.getString("controllers", "human,ai");
        String[] parts = savedControllers.split(",");
        if (parts.length == 2) {
            controllers[0] = parts[0].trim();
            controllers[1] = parts[1].trim();
        }
        String savedDepths = prefs.getString("controller_depth", "2,2");
        String[] depths = savedDepths.split(",");
        if (depths.length == 2) {
            controllerDepth[0] = parseInt(depths[0], 2);
            controllerDepth[1] = parseInt(depths[1], 2);
        }

        if (findCustomTheme(themeId) == null && !BoardTheme.isBuiltin(themeId)) {
            themeId = "auto";
        }
    }

    private void loadCustomThemes() {
        customThemes.clear();
        customThemes.addAll(ThemeStore.load(prefs));
    }

    private BoardTheme findCustomTheme(String id) {
        return ThemeStore.find(customThemes, id);
    }

    private void upsertCustomTheme(BoardTheme theme) {
        ThemeStore.upsert(customThemes, theme);
    }

    private void persistCustomThemes() {
        ThemeStore.persist(prefs, customThemes);
    }

    private void savePrefs() {
        prefs.edit()
            .putString("mode", mode)
            .putInt("human_color", humanColor)
            .putInt("ai_depth", aiDepth)
            .putBoolean("use_kanji", useKanji)
            .putBoolean("flip", flip)
            .putBoolean("show_eval_bar", showEvalBar)
            .putBoolean("show_legal", showLegal)
            .putBoolean("show_coords", showCoords)
            .putBoolean("drag_move", dragMove)
            .putString("eval_side", evalSide)
            .putInt("zoom", zoomPercent)
            .putString("theme", themeId)
            .putBoolean("use_controllers", useControllers)
            .putString("controllers", controllers[0] + "," + controllers[1])
            .putString(
                "controller_depth",
                controllerDepth[0] + "," + controllerDepth[1]
            )
            .apply();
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
                loadPieces();
                loadState();
            }
        });
    }

    private void loadEngineInfo() {
        request("GET", "/api/engine-info", "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) return;
                engineInfo = body;
                syncEnginePanel();
                updatePanels();
            }
        });
    }

    private void loadPieces() {
        request("GET", "/api/pieces", "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) return;
                JSONArray list = body.optJSONArray("pieces");
                if (list != null) allPieces = list;
                pieceByAbbrev.clear();
                for (int i = 0; i < allPieces.length(); i++) {
                    JSONObject piece = allPieces.optJSONObject(i);
                    if (piece == null) continue;
                    String abbrev = piece.optString("abbrev", "");
                    if (!abbrev.isEmpty()) pieceByAbbrev.put(abbrev, piece);
                }
                refreshPiecesList();
                JSONObject inspected = pieceByAbbrev.get(inspectedAbbrev);
                if (inspected != null) applyPieceInfo(inspected);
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

    // ── UI wiring ────────────────────────────────────────────────────

    private void wireButtons() {
        bind(R.id.new_game, new Runnable() {
            @Override public void run() {
                autoPlay = false;
                startAfterReset = false;
                resetToStart();
            }
        });
        bind(R.id.start_game, new Runnable() {
            @Override public void run() { startComputerGame(); }
        });
        bind(R.id.undo, new Runnable() {
            @Override public void run() { undo(); }
        });
        bind(R.id.redo, new Runnable() {
            @Override public void run() { redo(); }
        });
        bind(R.id.auto, new Runnable() {
            @Override public void run() {
                autoPlay = !autoPlay;
                updateToggleLabels();
                updateStateButtons();
                if (autoPlay) {
                    maybeAutoMove();
                } else {
                    showMessage("Auto-play paused", false);
                }
            }
        });
        bind(R.id.ai_move, new Runnable() {
            @Override public void run() { aiMove(); }
        });
        bind(R.id.analyze, new Runnable() {
            @Override public void run() { toggleAnalysis(); }
        });
        bind(R.id.kanji, new Runnable() {
            @Override public void run() {
                useKanji = !useKanji;
                boardView.setUseKanji(useKanji);
                savePrefs();
                updateToggleLabels();
                showMessage(useKanji ? "Kanji labels" : "English abbreviations", false);
            }
        });
        bind(R.id.flip, new Runnable() {
            @Override public void run() {
                flip = !flip;
                boardView.setFlipped(flip);
                evalBarView.setEvalSide(evalBlackOnRight());
                boardView.invalidate();
                savePrefs();
            }
        });
        bind(R.id.eval_bar, new Runnable() {
            @Override public void run() {
                showEvalBar = !showEvalBar;
                savePrefs();
                applyBoardOptions();
                updateToggleLabels();
            }
        });
        bind(R.id.eval_side, new Runnable() {
            @Override public void run() {
                evalSide = "right".equals(evalSide) ? "left" : "right";
                savePrefs();
                applyBoardOptions();
                updateToggleLabels();
            }
        });
        bind(R.id.legal, new Runnable() {
            @Override public void run() {
                showLegal = !showLegal;
                boardView.setShowLegal(showLegal);
                savePrefs();
                updateToggleLabels();
            }
        });
        bind(R.id.coords, new Runnable() {
            @Override public void run() {
                showCoords = !showCoords;
                boardView.setShowCoords(showCoords);
                savePrefs();
                updateToggleLabels();
            }
        });
        bind(R.id.drag, new Runnable() {
            @Override public void run() {
                dragMove = !dragMove;
                boardView.setDragMove(dragMove);
                savePrefs();
                updateToggleLabels();
            }
        });
        bind(R.id.fit, new Runnable() {
            @Override public void run() {
                boardView.fit();
                zoomPercent = 100;
                syncZoomControls();
                showMessage("Board fitted to screen", false);
            }
        });
        bind(R.id.zoom_out, new Runnable() {
            @Override public void run() {
                boardView.zoom(0.85f);
                syncZoomControls();
            }
        });
        bind(R.id.zoom_in, new Runnable() {
            @Override public void run() {
                boardView.zoom(1.18f);
                syncZoomControls();
            }
        });
        themeSelect.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) { showThemePickerDialog(); }
        });
        bind(R.id.load_theme, new Runnable() {
            @Override public void run() { showThemeLoadDialog(); }
        });
        bind(R.id.help, new Runnable() {
            @Override public void run() { showHelp(); }
        });
        bind(R.id.about, new Runnable() {
            @Override public void run() { showAbout(); }
        });

        bind(R.id.theme_colors, new Runnable() {
            @Override public void run() { showColorsDialog(); }
        });
        bind(R.id.theme_export, new Runnable() {
            @Override public void run() {
                saveTextFile(
                    "taikyoku-theme-" + currentTheme.id + ".json",
                    "application/json",
                    currentTheme.toJson()
                );
            }
        });
        bind(R.id.theme_copy, new Runnable() {
            @Override public void run() {
                copyText("Theme JSON", currentTheme.toJson());
                setThemeMessage("Theme JSON copied.");
            }
        });
        bind(R.id.theme_template, new Runnable() {
            @Override public void run() {
                copyText("Theme template", BoardTheme.template().toJson());
                setThemeMessage("Theme template copied.");
            }
        });
        bind(R.id.theme_reset, new Runnable() {
            @Override public void run() {
                themeId = "auto";
                currentTheme = BoardTheme.resolve("auto");
                savePrefs();
                refreshThemeControls();
                applyActiveTheme();
                setThemeMessage("Theme reset to Auto.");
            }
        });
        bind(R.id.theme_delete, new Runnable() {
            @Override public void run() { deleteCurrentTheme(); }
        });
        bind(R.id.theme_load_file, new Runnable() {
            @Override public void run() { showThemeLoadDialog(); }
        });

        bind(R.id.export_game, new Runnable() {
            @Override public void run() { exportGame("json"); }
        });
        bind(R.id.export_game_pgn, new Runnable() {
            @Override public void run() { exportGame("pgn"); }
        });

        bind(R.id.tsfen_save, new Runnable() {
            @Override public void run() { saveTsfen(); }
        });
        bind(R.id.tsfen_copy, new Runnable() {
            @Override public void run() { copyTsfen(); }
        });
        bind(R.id.tsfen_download, new Runnable() {
            @Override public void run() { downloadTsfen(); }
        });
        bind(R.id.tsfen_load, new Runnable() {
            @Override public void run() { loadTsfen(); }
        });

        bind(R.id.games_save, new Runnable() {
            @Override public void run() { saveGameToLibrary(); }
        });
        bind(R.id.games_load, new Runnable() {
            @Override public void run() { loadSelectedGame(); }
        });
        bind(R.id.games_delete, new Runnable() {
            @Override public void run() { deleteSelectedGame(); }
        });

        bind(R.id.analysis_start, new Runnable() {
            @Override public void run() { startAnalysis(); }
        });
        bind(R.id.analysis_stop, new Runnable() {
            @Override public void run() { stopAnalysis(); }
        });
        bind(R.id.analysis_restart, new Runnable() {
            @Override public void run() { restartAnalysis(); }
        });

        bind(R.id.review_back, new Runnable() {
            @Override public void run() { undo(); }
        });
        bind(R.id.review_forward, new Runnable() {
            @Override public void run() { redo(); }
        });
        bind(R.id.review_goto_btn, new Runnable() {
            @Override public void run() {
                gotoPly(parseInt(reviewGoto.getText().toString(), 0));
            }
        });

        bind(R.id.perft_run, new Runnable() {
            @Override public void run() { runPerft(); }
        });
        bind(R.id.analyze_run, new Runnable() {
            @Override public void run() { runAnalyzeDepth(); }
        });
        bind(R.id.refresh_eval, new Runnable() {
            @Override public void run() { refreshEval(); }
        });
        bind(R.id.refresh_diag, new Runnable() {
            @Override public void run() { refreshDiagnostics(); }
        });

        // Spinners and sliders.
        modeSelect.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                if (syncingMode) return;
                mode = MODES[Math.max(0, Math.min(MODES.length - 1, position))];
                useControllers = false;
                autoPlay = false;
                savePrefs();
                syncModeControls();
                updateToggleLabels();
                if (computerControlled()) {
                    showMessage("Two computer players: press ▶ Start to begin.", false);
                }
                maybeAutoMove();
            }
            @Override public void onNothingSelected(AdapterView<?> parent) { }
        });
        colorSelect.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                if (syncingMode) return;
                humanColor = position;
                savePrefs();
                maybeAutoMove();
            }
            @Override public void onNothingSelected(AdapterView<?> parent) { }
        });
        aiDepthSelect.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                if (syncingMode) return;
                aiDepth = Math.max(0, Math.min(12, position));
                savePrefs();
            }
            @Override public void onNothingSelected(AdapterView<?> parent) { }
        });
        boardStyleSelect.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                if (syncingStyle) return;
                if (position == currentTheme.boardStyle) return;
                editTheme(currentTheme.withStyles(position, currentTheme.pieceStyle));
            }
            @Override public void onNothingSelected(AdapterView<?> parent) { }
        });
        pieceStyleSelect.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                if (syncingStyle) return;
                if (position == currentTheme.pieceStyle) return;
                editTheme(currentTheme.withStyles(currentTheme.boardStyle, position));
            }
            @Override public void onNothingSelected(AdapterView<?> parent) { }
        });

        blackController.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                if (syncingPlayers) return;
                controllers[0] = CONTROLLERS[Math.max(0, Math.min(2, position))];
                useControllers = true;
                autoPlay = false;
                savePrefs();
                syncModeControls();
                maybeAutoMove();
            }
            @Override public void onNothingSelected(AdapterView<?> parent) { }
        });
        whiteController.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                if (syncingPlayers) return;
                controllers[1] = CONTROLLERS[Math.max(0, Math.min(2, position))];
                useControllers = true;
                autoPlay = false;
                savePrefs();
                syncModeControls();
                maybeAutoMove();
            }
            @Override public void onNothingSelected(AdapterView<?> parent) { }
        });

        zoomRange.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onProgressChanged(SeekBar seekBar, int progress, boolean fromUser) {
                if (!fromUser) return;
                zoomPercent = 70 + progress;
                boardView.setZoomPercent(zoomPercent);
                zoomLabel.setText(zoomPercent + "%");
                savePrefs();
            }
            @Override public void onStartTrackingTouch(SeekBar seekBar) { }
            @Override public void onStopTrackingTouch(SeekBar seekBar) { }
        });

        reviewSlider.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onProgressChanged(SeekBar seekBar, int progress, boolean fromUser) {
                if (!fromUser) return;
                reviewPlyView.setText(
                    "ply " + progress + "/" + seekBar.getMax()
                );
            }
            @Override public void onStartTrackingTouch(SeekBar seekBar) { }
            @Override public void onStopTrackingTouch(SeekBar seekBar) {
                if (!updatingReview) gotoPly(seekBar.getProgress());
            }
        });

        piecesList.setOnItemClickListener(new AdapterView.OnItemClickListener() {
            @Override public void onItemClick(AdapterView<?> parent, View view, int position, long id) {
                if (position < 0 || position >= filteredPieces.size()) return;
                showPieceInfo(filteredPieces.get(position));
            }
        });
        gamesList.setOnItemClickListener(new AdapterView.OnItemClickListener() {
            @Override public void onItemClick(AdapterView<?> parent, View view, int position, long id) {
                selectedGamePosition = position;
                if (position >= 0 && position < gameFilterIndexes.size()) {
                    JSONObject game = games.optJSONObject(gameFilterIndexes.get(position));
                    if (game != null) {
                        String name = game.optString("name", "");
                        gamesName.setText(name);
                    }
                }
            }
        });
    }

    private void bind(int id, final Runnable action) {
        Button button = (Button) findViewById(id);
        if (button == null) return;
        buttons.add(button);
        button.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                if (busy) return;
                action.run();
            }
        });
    }

    private void setupSpinners() {
        syncingMode = true;
        modeSelect.setSelection(indexOf(MODES, mode));
        colorSelect.setSelection(humanColor == 0 ? 0 : 1);
        aiDepthSelect.setSelection(Math.max(0, Math.min(12, aiDepth)));
        syncingMode = false;

        syncingPlayers = true;
        blackController.setSelection(indexOf(CONTROLLERS, controllers[0]));
        whiteController.setSelection(indexOf(CONTROLLERS, controllers[1]));
        blackDepth.setText(String.valueOf(controllerDepth[0]));
        whiteDepth.setText(String.valueOf(controllerDepth[1]));
        syncingPlayers = false;

        syncingStyle = true;
        boardStyleSelect.setSelection(currentTheme.boardStyle);
        pieceStyleSelect.setSelection(currentTheme.pieceStyle);
        syncingStyle = false;

        syncModeControls();
        syncZoomControls();
    }

    private void setupTextWatchers() {
        piecesFilter.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { }
            @Override public void afterTextChanged(Editable s) {
                pieceFilter = s.toString().trim().toLowerCase(Locale.ROOT);
                refreshPiecesList();
            }
        });
        gamesFilter.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { }
            @Override public void afterTextChanged(Editable s) {
                refreshGames();
            }
        });
        blackDepth.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { }
            @Override public void afterTextChanged(Editable s) {
                if (syncingPlayers) return;
                controllerDepth[0] = Math.max(0, Math.min(12, parseInt(s.toString(), 0)));
                savePrefs();
            }
        });
        whiteDepth.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { }
            @Override public void afterTextChanged(Editable s) {
                if (syncingPlayers) return;
                controllerDepth[1] = Math.max(0, Math.min(12, parseInt(s.toString(), 0)));
                savePrefs();
            }
        });
    }

    private void applyBoardOptions() {
        boardView.setUseKanji(useKanji);
        boardView.setShowLegal(showLegal);
        boardView.setShowCoords(showCoords);
        boardView.setDragMove(dragMove);
        boardView.setFlipped(flip);
        boardView.setZoomPercent(zoomPercent);
        evalBarView.setVisibility(showEvalBar ? View.VISIBLE : View.GONE);
        evalBarView.setEvalSide(evalBlackOnRight());
        syncZoomControls();
    }

    private void syncZoomControls() {
        zoomPercent = boardView.getZoomPercent();
        int progress = Math.max(0, Math.min(110, zoomPercent - 70));
        if (zoomRange.getProgress() != progress) zoomRange.setProgress(progress);
        zoomLabel.setText(zoomPercent + "%");
    }

    private void updateToggleLabels() {
        setToggleState(autoButton, getString(R.string.auto), autoPlay);
        setToggleState(
            kanjiButton,
            getString(useKanji ? R.string.kanji : R.string.abbr),
            useKanji
        );
        setToggleState(legalButton, getString(R.string.legal), showLegal);
        setToggleState(coordsButton, getString(R.string.coords), showCoords);
        setToggleState(
            dragButton,
            getString(dragMove ? R.string.drag_on : R.string.drag_off),
            dragMove
        );
        setToggleState(evalBarButton, getString(R.string.eval_bar), showEvalBar);
        evalSideButton.setText(
            "left".equals(evalSide) ? R.string.eval_left : R.string.eval_right
        );
        syncModeControls();
    }

    /**
     * Label a toolbar toggle and let colour carry its state, like the web.
     * No check marks: the active option uses the accent fill.
     */
    private void setToggleState(Button button, String label, boolean active) {
        if (button == null) return;
        button.setText(label);
        if (pageTheme != null) {
            UiTheme.applyToggle(this, button, pageTheme, active);
        }
    }

    private void syncModeControls() {
        boolean computer = computerControlled();
        startGameButton.setVisibility(computer ? View.VISIBLE : View.GONE);
        startGameButton.setText(
            autoPlay ? R.string.pause_game : R.string.start_game
        );

        int colorVisibility = computer ? View.GONE : View.VISIBLE;
        colorSelect.setVisibility(colorVisibility);
        colorLabelView.setVisibility(colorVisibility);

        boolean hideDepth = !useControllers && "random_vs_random".equals(mode);
        int depthVisibility = hideDepth ? View.GONE : View.VISIBLE;
        aiDepthSelect.setVisibility(depthVisibility);
        depthLabelView.setVisibility(depthVisibility);
    }

    // ── Controllers and auto-play ────────────────────────────────────

    private boolean computerControlled() {
        if (useControllers) {
            return !"human".equals(controllers[0]) && !"human".equals(controllers[1]);
        }
        return "ai_vs_ai".equals(mode) || "random_vs_random".equals(mode);
    }

    private String controllerFor(int side) {
        if (useControllers) return controllers[side == 0 ? 0 : 1];
        if ("human_vs_random".equals(mode)) {
            return side == humanColor ? "human" : "random";
        }
        if ("human_vs_ai".equals(mode)) {
            return side == humanColor ? "human" : "ai";
        }
        if ("random_vs_random".equals(mode)) return "random";
        return "ai";
    }

    private int depthForSide(int side) {
        if (useControllers) return controllerDepth[side == 0 ? 0 : 1];
        if ("random_vs_random".equals(mode) || "human_vs_random".equals(mode)) {
            return 0;
        }
        return aiDepth;
    }

    private void maybeAutoMove() {
        if (!engineReady || state == null || busy || analysisActive) return;
        if (state.optBoolean("game_over", false)) return;
        if (autoScheduled) return;
        int side = state.optInt("side_to_move", 0);
        String kind = controllerFor(side);
        if ("human".equals(kind)) return;
        boolean bothComputer = computerControlled();
        if (bothComputer && !autoPlay) return;
        autoScheduled = true;
        ui.postDelayed(new Runnable() {
            @Override public void run() {
                autoScheduled = false;
                performAutoMove();
            }
        }, AI_DELAY_MS);
    }

    private void performAutoMove() {
        if (!engineReady || state == null || busy || analysisActive) return;
        if (state.optBoolean("game_over", false)) return;
        int side = state.optInt("side_to_move", 0);
        String kind = controllerFor(side);
        if ("human".equals(kind)) return;
        if (computerControlled() && !autoPlay) return;
        if ("random".equals(kind)) randomMove();
        else aiMoveWithDepth(depthForSide(side));
    }

    private void startComputerGame() {
        if (autoPlay) {
            autoPlay = false;
            updateToggleLabels();
            updateStateButtons();
            showMessage("Game paused", false);
            return;
        }
        autoPlay = false;
        startAfterReset = true;
        resetToStart();
    }

    // ── Game actions ─────────────────────────────────────────────────

    private void resetToStart() {
        setBusy(true);
        showMessage("Starting a new game…", false);
        request("POST", "/api/new-game", "{}", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    startAfterReset = false;
                    setBusy(false);
                    showMessage(error, true);
                    return;
                }
                timelineLen = 0;
                lastSearch = null;
                lastRootMoves = null;
                lastPv = null;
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
                autoPlay = false;
                lastSearch = null;
                lastRootMoves = null;
                lastPv = null;
                JSONObject next = body.optJSONObject("board");
                skipAutoMove = true;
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
                timelineLen = Math.max(timelineLen, body.optInt("timeline_len", timelineLen));
                lastSearch = null;
                lastRootMoves = null;
                lastPv = null;
                JSONObject next = body.optJSONObject("board");
                skipAutoMove = true;
                if (next != null) applyBoard(next, null);
                else loadState();
            }
        });
    }

    private void gotoPly(final int ply) {
        setBusy(true);
        showMessage("Jumping to ply " + ply + "…", false);
        JSONObject body = new JSONObject();
        try {
            body.put("ply", Math.max(0, ply));
        } catch (Exception error) {
            setBusy(false);
            showMessage(describe(error), true);
            return;
        }
        request("POST", "/api/goto", body.toString(), new Callback() {
            @Override public void done(JSONObject response, String error) {
                if (error != null) {
                    setBusy(false);
                    showMessage(error, true);
                    return;
                }
                timelineLen = Math.max(timelineLen, response.optInt("timeline_len", timelineLen));
                lastSearch = null;
                lastRootMoves = null;
                lastPv = null;
                JSONObject next = response.optJSONObject("board");
                skipAutoMove = true;
                if (next != null) applyBoard(next, null);
                else loadState();
                if (!response.optBoolean("ok", false)) {
                    showMessage(response.optString("error", "Cannot jump there"), true);
                }
            }
        });
    }

    private void aiMove() {
        int side = state == null ? 0 : state.optInt("side_to_move", 0);
        aiMoveWithDepth(depthForSide(side));
    }

    private void aiMoveWithDepth(final int depth) {
        JSONObject body = new JSONObject();
        try {
            body.put("depth", Math.max(0, Math.min(12, depth)));
            body.put("time_limit", depth == 0 ? 0 : AI_TIME_MS);
        } catch (Exception error) {
            showMessage(describe(error), true);
            return;
        }
        setBusy(true);
        showMessage(
            depth == 0 ? "Random move…" : "AI is thinking (depth " + depth + ")…",
            false
        );
        request("POST", "/api/ai-move", body.toString(), new Callback() {
            @Override public void done(JSONObject response, String error) {
                if (error != null) {
                    autoPlay = false;
                    setBusy(false);
                    showMessage(error, true);
                    loadState();
                    return;
                }
                JSONObject search = response.optJSONObject("search");
                if (search != null) lastSearch = search;
                if (!response.optBoolean("ok", false)) {
                    autoPlay = false;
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

    private void randomMove() {
        setBusy(true);
        showMessage("Random player is choosing…", false);
        request("GET", "/api/legal-moves", "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    autoPlay = false;
                    setBusy(false);
                    showMessage(error, true);
                    return;
                }
                JSONArray moves = body.optJSONArray("moves");
                if (moves == null || moves.length() == 0) {
                    autoPlay = false;
                    setBusy(false);
                    showMessage("No legal moves for the random player", true);
                    return;
                }
                int index = (int) Math.floor(Math.random() * moves.length());
                JSONObject move = moves.optJSONObject(index);
                if (move == null) move = moves.optJSONObject(0);
                JSONObject requestBody = new JSONObject();
                try {
                    JSONArray from = move.optJSONArray("from");
                    JSONArray to = move.optJSONArray("to");
                    requestBody.put("from", from == null ? new JSONArray().put(0).put(0) : from);
                    requestBody.put("to", to == null ? new JSONArray().put(0).put(0) : to);
                    requestBody.put("promotion", move.optBoolean("promotion", false));
                    if (move.has("mid_sq") && !move.isNull("mid_sq")) {
                        requestBody.put("mid_sq", move.optInt("mid_sq"));
                    } else {
                        requestBody.put("mid_sq", JSONObject.NULL);
                    }
                } catch (Exception failure) {
                    setBusy(false);
                    showMessage(describe(failure), true);
                    return;
                }
                request("POST", "/api/move", requestBody.toString(), new Callback() {
                    @Override public void done(JSONObject response, String failure) {
                        if (failure != null) {
                            autoPlay = false;
                            setBusy(false);
                            showMessage(failure, true);
                            loadState();
                            return;
                        }
                        if (!response.optBoolean("ok", false)) {
                            autoPlay = false;
                            setBusy(false);
                            showMessage(response.optString("error", "Illegal move"), true);
                            loadState();
                            return;
                        }
                        JSONObject next = response.optJSONObject("board");
                        if (next != null) applyBoard(next, response.optJSONObject("last_move"));
                        else loadState();
                    }
                });
            }
        });
    }

    // ── Board interaction ────────────────────────────────────────────

    @Override
    public void onSquareTapped(int row, int col) {
        if (busy || state == null) return;
        BoardView.Cell cell = boardView.pieceAt(row, col);

        if (boardView.isGameOver()) {
            if (cell != null) inspectCell(row, col, cell);
            else showMessage("Game over · press New Game to play again.", false);
            return;
        }

        if (selectedRow >= 0) {
            List<MoveChoice> matches = matchesFor(row, col);
            if (!matches.isEmpty()) {
                chooseTarget(matches);
                return;
            }
            if (cell != null && cell.color == sideToMove) {
                // Re-selecting a friendly piece must also refresh the inspector;
                // otherwise the movement diagram keeps showing the first piece.
                inspectCell(row, col, cell);
                select(row, col, cell, -1, -1);
                return;
            }
            clearSelection();
            if (cell != null) inspectCell(row, col, cell);
            else showMessage("Empty square (" + row + ", " + col + ")", false);
            return;
        }

        if (cell == null) {
            boardView.clearInspect();
            showMessage("Empty square (" + row + ", " + col + ")", false);
            return;
        }
        inspectCell(row, col, cell);
        if (cell.color == sideToMove) select(row, col, cell, -1, -1);
    }

    @Override
    public void onPieceDropped(int fromRow, int fromCol, int toRow, int toCol) {
        if (busy || state == null || !dragMove) return;
        if (boardView.isGameOver()) return;
        BoardView.Cell cell = boardView.pieceAt(fromRow, fromCol);
        if (cell == null || cell.color != sideToMove) {
            showMessage("Drag one of the side-to-move pieces.", true);
            return;
        }
        if (fromRow == toRow && fromCol == toCol) return;
        inspectCell(fromRow, fromCol, cell);
        select(fromRow, fromCol, cell, toRow, toCol);
    }

    private void select(
        final int row,
        final int col,
        final BoardView.Cell cell,
        final int dropRow,
        final int dropCol
    ) {
        selectedRow = row;
        selectedCol = col;
        legalTargets.clear();
        boardView.setSelection(row, col);
        boardView.setLegalTargets(legalTargets);
        showMessage(describe(cell) + " · loading moves…", false);

        request("GET", "/api/moves?r=" + row + "&c=" + col, "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (selectedRow != row || selectedCol != col) return;
                if (error != null) {
                    showMessage(describe(cell) + " · " + error, true);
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
                if (dropRow >= 0) {
                    List<MoveChoice> matches = matchesFor(dropRow, dropCol);
                    if (!matches.isEmpty()) {
                        chooseTarget(matches);
                        return;
                    }
                    showMessage("That square is not a legal destination.", true);
                }
                showMessage(
                    describe(cell) + " · " + legalTargets.size() + " legal move(s)",
                    false
                );
            }
        });
    }

    private List<MoveChoice> matchesFor(int row, int col) {
        List<MoveChoice> matches = new ArrayList<>();
        for (MoveChoice move : legalTargets) {
            if (move.toRow == row && move.toCol == col) matches.add(move);
        }
        return matches;
    }

    private void inspectCell(int row, int col, BoardView.Cell cell) {
        boardView.setInspect(row, col);
        inspectedAbbrev = cell.piece;
        inspectSide = cell.color;
        inspectTitle.setText("(" + row + ", " + col + ") · " + cell.side());
        inspectPreview.setPiece(cell.piece, inspectSide);
        inspectName.setText(cell.name.isEmpty() ? cell.piece : cell.name);
        inspectAbbrev.setText("[" + cell.piece + "]");
        inspectValue.setText("value " + cell.value);
        inspectPromotes.setText("no promotion");
        inspectPromotedFrom.setText("—");
        inspectBetza.setText("—");
        inspectTags.setText(cell.side() + (cell.royal ? " · royal" : ""));
        inspectHint.setText("Loading movement data…");
        inspectHint.setVisibility(View.VISIBLE);
        inspectDiagram.setVisibility(View.GONE);
        inspectMovement.setVisibility(View.GONE);
        showMessage(describe(cell) + " at (" + row + ", " + col + ")", false);

        JSONObject cached = pieceByAbbrev.get(cell.piece);
        if (cached != null) {
            applyPieceInfo(cached);
            return;
        }
        final String abbrev = cell.piece;
        request("GET", "/api/piece-info/" + Uri.encode(abbrev), "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (!abbrev.equals(inspectedAbbrev)) return;
                if (error != null) {
                    inspectHint.setText("Movement data unavailable: " + error);
                    return;
                }
                pieceByAbbrev.put(abbrev, body);
                applyPieceInfo(body);
            }
        });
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

    // ── Analysis ─────────────────────────────────────────────────────

    private void toggleAnalysis() {
        if (analysisActive) stopAnalysis();
        else startAnalysis();
    }

    private void startAnalysis() {
        if (analysisActive || state == null) return;
        autoPlay = false;
        analysisActive = true;
        analysisGeneration++;
        updateToggleLabels();
        updateStateButtons();
        analysisStatusView.setText("Starting engine…");
        runAnalysis(analysisGeneration);
    }

    private void stopAnalysis() {
        if (!analysisActive) return;
        analysisActive = false;
        analysisGeneration++;
        analysisStatusView.setText("Analysis paused");
        updateStateButtons();
        maybeAutoMove();
    }

    private void restartAnalysis() {
        if (!analysisActive) {
            startAnalysis();
            return;
        }
        analysisGeneration++;
        analysisStatusView.setText("Applying settings…");
        runAnalysis(analysisGeneration);
    }

    @SuppressWarnings("deprecation")
    private void runAnalysis(final int generation) {
        if (!analysisActive || generation != analysisGeneration || state == null) return;
        final int depth = Math.max(1, Math.min(12, parseInt(analysisDepth.getText().toString(), 4)));
        int cpu = Math.max(10, Math.min(100, parseInt(analysisCpu.getText().toString(), 100)));
        final int budget = Math.max(200, ANALYSIS_TIME_MS * cpu / 100);
        analysisStatusView.setTextColor(
            pageTheme == null ? getResources().getColor(R.color.muted) : pageTheme.muted
        );
        analysisStatusView.setText("Analyzing d" + depth + " · " + budget + " ms");
        JSONObject body = new JSONObject();
        try {
            body.put("depth", depth);
            body.put("time_limit", budget);
        } catch (Exception error) {
            analysisStatusView.setText("Analysis failed: " + describe(error));
            analysisActive = false;
            updateStateButtons();
            return;
        }
        request("POST", "/api/search", body.toString(), new Callback() {
            @Override public void done(JSONObject response, String error) {
                if (!analysisActive || generation != analysisGeneration) return;
                if (error != null) {
                    analysisStatusView.setTextColor(
                        pageTheme == null ? getResources().getColor(R.color.err) : pageTheme.err
                    );
                    analysisStatusView.setText("Analysis failed: " + error);
                    analysisActive = false;
                    updateStateButtons();
                    return;
                }
                JSONObject search = response.optJSONObject("search");
                lastSearch = search != null ? search : response;
                applyAnalysisResult(response);
                analysisStatusView.setText(
                    "Ready · d" + response.optInt("depth", depth) + " · " +
                    formatNumber(response.optLong("nodes", 0)) + " nodes"
                );
                updatePanels();
                if (analysisActive && generation == analysisGeneration) {
                    ui.postDelayed(new Runnable() {
                        @Override public void run() {
                            runAnalysis(generation);
                        }
                    }, 60);
                }
            }
        });
    }

    private void applyAnalysisResult(JSONObject response) {
        int lines = Math.max(1, Math.min(5, parseInt(analysisLines.getText().toString(), 3)));
        JSONArray pv = response.optJSONArray("pv");
        List<String> pvLabels = new ArrayList<>();
        if (pv != null) {
            List<String> seen = new ArrayList<>();
            for (int i = 0; i < pv.length() && pvLabels.size() < lines; i++) {
                JSONObject move = pv.optJSONObject(i);
                if (move == null) continue;
                String key = moveKey(move);
                if (seen.contains(key)) continue;
                seen.add(key);
                pvLabels.add(moveLabel(move));
            }
            if (pv.length() > 0) lastPv = pv.optJSONObject(0);
        }
        analysisPvView.setText(
            pvLabels.isEmpty()
                ? "No principal variation yet."
                : join("  ", pvLabels)
        );

        JSONArray roots = response.optJSONArray("root_moves");
        lastRootMoves = roots;
        List<String> candidates = new ArrayList<>();
        List<String> tree = new ArrayList<>();
        if (roots != null) {
            for (int i = 0; i < roots.length() && i < Math.max(lines, 5); i++) {
                JSONObject entry = roots.optJSONObject(i);
                if (entry == null) continue;
                JSONObject move = entry.optJSONObject("mv");
                if (move == null) continue;
                int score = entry.optInt("score", 0);
                String line = "#" + (i + 1) + "  " +
                    (score > 0 ? "+" : "") + score + "  " + moveLabel(move);
                candidates.add(line);
                if (i < lines) tree.add(line);
            }
        }
        if (candidates.isEmpty() && lastPv != null) {
            String line = "best  " + moveLabel(lastPv);
            candidates.add(line);
            tree.add(line);
        }
        analysisCandidatesView.setText(join("\n", candidates));
        searchTreeView.setText(
            tree.isEmpty() ? "No search yet." : join("\n", tree)
        );

        JSONObject best = response.optJSONObject("best_move");
        if (best != null && !tree.contains("best  " + moveLabel(best))) {
            // Keep a compact primary line even when root moves are unavailable.
            analysisCandidatesView.setText(
                "best  " + moveLabel(best) +
                (candidates.isEmpty() ? "" : "\n" + join("\n", candidates))
            );
        }
    }

    private void updateAnalysisButtons() {
        boolean enabled = !busy;
        analysisStartButton.setEnabled(enabled && !analysisActive);
        analysisStopButton.setEnabled(enabled && analysisActive);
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
        lastRootMoves = null;
        lastPv = null;
        searchTreeView.setText("No search yet.");
        int plies = moveLogLength();
        timelineLen = Math.max(timelineLen, plies);
        if (!tsfenBox.isFocused()) {
            tsfenBox.setText(boardState.optString("tsfen", ""));
        }
        updatePanels();
        setBusy(false);
        if (startAfterReset) {
            startAfterReset = false;
            autoPlay = true;
        }
        updateToggleLabels();
        updateStateButtons();

        boolean over = boardState.optBoolean("game_over", false);
        if (over) {
            autoPlay = false;
            updateToggleLabels();
            showMessage("Game over · " + resultLabel() + drawSuffix(), false);
        } else if (
            moveLogLength() == 0 && "human".equals(controllerFor(sideToMove))
        ) {
            showMessage(getString(R.string.tap_piece), false);
        } else {
            showMessage(getString(R.string.ready), false);
        }
        if (analysisActive && !over) {
            analysisGeneration++;
            runAnalysis(analysisGeneration);
        }
        // The web frontend only kicks its auto-play loop after a move, a reset,
        // or a controller change. Navigation (undo/redo/goto) and loading a
        // TSFEN must leave the AI idle so the user can inspect that position.
        if (skipAutoMove) skipAutoMove = false;
        else maybeAutoMove();
    }

    private void updatePanels() {
        if (state == null) return;
        updatePositionPanel();
        updateEnginePanel();
        updateMoveLog();
        updateReview();
        updateChart();
        updateEvalBar();
        updateAnalysisButtons();
    }

    @SuppressWarnings("deprecation")
    private void updatePositionPanel() {
        int black = state.optInt("black_pieces", 0);
        int white = state.optInt("white_pieces", 0);
        boolean over = state.optBoolean("game_over", false);
        int moveNumber = state.optInt("move_number", 0);

        if (over) {
            statusView.setText("Game over · " + resultLabel() + drawSuffix());
        } else {
            statusView.setText(
                (sideToMove == 0 ? "Black" : "White") + " to move · " +
                black + " vs " + white + " pieces · move " + moveNumber
            );
        }

        infoTurn.setText(sideToMove == 0 ? "Black" : "White");
        infoMove.setText(String.valueOf(moveNumber));
        infoPieces.setText(black + " / " + white);
        infoMaterial.setText(formatScore(state.optInt("material_score", 0)));
        infoEval.setText(formatScore(state.optInt("eval_score", 0)));
        infoProgress.setText(
            state.optInt("no_progress_plies", 0) + " / " + NO_PROGRESS_DRAW_PLIES
        );
        infoRepetition.setText(
            state.optInt("repetition_count", 0) + " / " +
            state.optInt("repetition_limit", 3)
        );
        boolean repeated = state.optBoolean("repetition_reached", false);
        infoRepetition.setTextColor(
            pageTheme == null
                ? getResources().getColor(repeated ? R.color.err : R.color.text)
                : (repeated ? pageTheme.err : pageTheme.text)
        );
    }

    private void updateEnginePanel() {
        if (engineInfo != null) {
            engineBackend.setText(engineInfo.optString("eval_backend", "—"));
            engineHash.setText(engineInfo.optInt("hash_mb", 0) + " MB");
            enginePieces.setText(engineInfo.optInt("piece_types", 0) + " types");
            JSONArray techniques = engineInfo.optJSONArray("search_techniques");
            engineTechniques.setText(
                techniques == null
                    ? "—"
                    : techniques.length() + " enabled"
            );
        }
        if (lastSearch != null) {
            searchDepth.setText("d" + lastSearch.optInt("depth", 0));
            searchScore.setText(formatScore(lastSearch.optInt("score", 0)));
            searchNodes.setText(formatNodes(lastSearch.optLong("nodes", 0)));
            searchTime.setText(lastSearch.optLong("time_ms", 0) + " ms");
        } else {
            searchDepth.setText("—");
            searchScore.setText("—");
            searchNodes.setText("—");
            searchTime.setText("—");
        }
    }

    private void syncEnginePanel() {
        updateEnginePanel();
    }

    private void updateMoveLog() {
        JSONArray log = state.optJSONArray("move_log");
        if (log == null || log.length() == 0) {
            moveLogView.setText("No moves yet");
            return;
        }
        int start = Math.max(0, log.length() - MOVE_LOG_LIMIT);
        StringBuilder out = new StringBuilder();
        if (start > 0) out.append("… ").append(start).append(" earlier move(s)\n");
        for (int i = start; i < log.length(); i++) {
            if (i > start) out.append('\n');
            out.append(log.optString(i, ""));
        }
        moveLogView.setText(out.toString());
    }

    private void updateReview() {
        int plies = moveLogLength();
        timelineLen = Math.max(timelineLen, plies);
        updatingReview = true;
        reviewSlider.setMax(timelineLen);
        reviewSlider.setProgress(Math.min(plies, timelineLen));
        updatingReview = false;
        reviewPlyView.setText("ply " + plies + "/" + timelineLen);
    }

    private void updateChart() {
        JSONArray history = state.optJSONArray("score_history");
        scoreChartView.setScores(history);
    }

    private void updateEvalBar() {
        int material = state.optInt("material_score", 0);
        int eval = state.optInt("eval_score", 0);
        evalBarView.setScores(material, eval);
        evalBarView.setVisibility(showEvalBar ? View.VISIBLE : View.GONE);
        evalBarView.setEvalSide(evalBlackOnRight());
    }

    /** Which end of the horizontal bar Black occupies. Flip reverses it. */
    private boolean evalBlackOnRight() {
        return "right".equals(evalSide) != flip;
    }

    private int moveLogLength() {
        JSONArray log = state == null ? null : state.optJSONArray("move_log");
        return log == null ? 0 : log.length();
    }

    // ── Engine tools ─────────────────────────────────────────────────

    private void runPerft() {
        final int depth = Math.max(1, Math.min(4, parseInt(perftDepth.getText().toString(), 2)));
        setBusy(true);
        showMessage("Running perft d" + depth + "…", false);
        request("GET", "/api/perft?depth=" + depth, "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                setBusy(false);
                if (error != null) {
                    toolOutput.setText("Perft failed: " + error);
                    showMessage(error, true);
                    return;
                }
                toolOutput.setText(
                    "Perft d" + body.optInt("depth", depth) + ": " +
                    formatNumber(body.optLong("nodes", 0)) + " nodes in " +
                    body.optLong("time_ms", 0) + " ms"
                );
                showMessage("Perft finished", false);
            }
        });
    }

    private void runAnalyzeDepth() {
        final int depth = Math.max(1, Math.min(12, parseInt(analyzeDepth.getText().toString(), 2)));
        setBusy(true);
        showMessage("Analyzing d" + depth + "…", false);
        JSONObject body = new JSONObject();
        try {
            body.put("depth", depth);
            body.put("time_limit", AI_TIME_MS);
        } catch (Exception error) {
            setBusy(false);
            showMessage(describe(error), true);
            return;
        }
        request("POST", "/api/search", body.toString(), new Callback() {
            @Override public void done(JSONObject response, String error) {
                setBusy(false);
                if (error != null) {
                    toolOutput.setText("Analysis failed: " + error);
                    showMessage(error, true);
                    return;
                }
                JSONObject search = response.optJSONObject("search");
                lastSearch = search != null ? search : response;
                applyAnalysisResult(response);
                toolOutput.setText(
                    "Analysis d" + response.optInt("depth", depth) + ": score " +
                    response.optInt("score", 0) + ", " +
                    formatNumber(response.optLong("nodes", 0)) + " nodes, " +
                    response.optLong("time_ms", 0) + " ms"
                );
                updatePanels();
            }
        });
    }

    private void refreshEval() {
        request("GET", "/api/evaluate", "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    toolOutput.setText("Eval failed: " + error);
                    return;
                }
                int material = body.optInt("material_score", 0);
                int eval = body.optInt("eval_score", 0);
                evalBarView.setScores(material, eval);
                toolOutput.setText(
                    "Eval " + eval + " (STM) · material " + material +
                    " (B) · pieces " + body.optInt("black_pieces", 0) +
                    " / " + body.optInt("white_pieces", 0)
                );
            }
        });
    }

    private void refreshDiagnostics() {
        request("GET", "/api/debug", "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    toolOutput.setText("Diagnostics failed: " + error);
                    return;
                }
                toolOutput.setText(
                    "version " + body.optString("version", "—") +
                    " · profile " + body.optString("build_profile", "—") +
                    "\narch " + body.optString("target_arch", "—") +
                    " · os " + body.optString("target_os", "—") +
                    " · simd " + body.optString("simd_backend", "—") +
                    "\nsearch slots " + body.optInt("max_concurrent_searches", 0) +
                    " · body limit " + body.optInt("max_body_bytes", 0)
                );
                loadEngineInfo();
            }
        });
    }

    // ── TSFEN and export ─────────────────────────────────────────────

    private void saveTsfen() {
        request("GET", "/api/save", "", new Callback() {
            @Override public void done(JSONObject body, String error) {
                if (error != null) {
                    showMessage(error, true);
                    return;
                }
                String tsfen = body.optString("tsfen", "");
                tsfenBox.setText(tsfen);
                showMessage("Exported TSFEN (" + tsfen.length() + " chars)", false);
            }
        });
    }

    private void copyTsfen() {
        String tsfen = tsfenText();
        if (tsfen.isEmpty()) {
            showMessage("Nothing to copy yet", true);
            return;
        }
        copyText("TSFEN", tsfen);
        showMessage("TSFEN copied to clipboard", false);
    }

    private void downloadTsfen() {
        String tsfen = tsfenText();
        if (tsfen.isEmpty()) {
            showMessage("Nothing to download yet", true);
            return;
        }
        String name = "taikyoku-move-" +
            (state == null ? 1 : state.optInt("move_number", 1)) + ".tsfen";
        saveTextFile(name, "text/plain", tsfen);
    }

    private void loadTsfen() {
        String tsfen = tsfenBox.getText().toString().trim();
        if (tsfen.isEmpty()) {
            showMessage("Paste a TSFEN string first", true);
            return;
        }
        loadTsfenInternal(tsfen);
    }

    private void loadTsfenInternal(final String tsfen) {
        setBusy(true);
        showMessage("Loading position…", false);
        JSONObject body = new JSONObject();
        try {
            body.put("tsfen", tsfen);
        } catch (Exception error) {
            setBusy(false);
            showMessage(describe(error), true);
            return;
        }
        request("POST", "/api/load", body.toString(), new Callback() {
            @Override public void done(JSONObject response, String error) {
                if (error != null) {
                    setBusy(false);
                    showMessage(error, true);
                    return;
                }
                autoPlay = false;
                timelineLen = 0;
                lastSearch = null;
                lastRootMoves = null;
                lastPv = null;
                skipAutoMove = true;
                applyBoard(response, null);
                showMessage("Position loaded", false);
            }
        });
    }

    private String tsfenText() {
        String text = tsfenBox.getText().toString().trim();
        if (!text.isEmpty()) return text;
        return state == null ? "" : state.optString("tsfen", "");
    }

    private void exportGame(String format) {
        if (state == null) {
            showMessage("No game to export yet", true);
            return;
        }
        Date now = new Date();
        String content;
        String name;
        String mime;
        if ("pgn".equals(format)) {
            content = buildPgn(state, now, engineInfo);
            name = gameFileName(now, state.optInt("move_number", 1), "pgn");
            mime = "application/x-chess-pgn";
        } else {
            content = pretty(buildGameFile(state, now, engineInfo)) + "\n";
            name = gameFileName(now, state.optInt("move_number", 1), "json");
            mime = "application/json";
        }
        saveTextFile(name, mime, content);
        int plies = moveLogLength();
        showMessage(
            "Game exported as " + format.toUpperCase(Locale.ROOT) +
            " (" + plies + (plies == 1 ? " ply)" : " plies)"),
            false
        );
    }

    private JSONObject buildGameFile(JSONObject board, Date now, JSONObject info) {
        JSONObject root = new JSONObject();
        try {
            root.put("format", "taikyokushogi-game");
            root.put("version", 1);
            root.put("exported_at", isoNow(now));
            root.put("app", "taikyokushogi-native");
            if (info != null) {
                JSONObject engine = new JSONObject();
                engine.put("name", info.optString("name", "taikyokushogi"));
                engine.put("version", info.optString("version", ""));
                root.put("engine", engine);
            } else {
                root.put("engine", JSONObject.NULL);
            }
            root.put("tsfen", board.optString("tsfen", ""));
            JSONArray moves = new JSONArray();
            JSONArray log = board.optJSONArray("move_log");
            if (log != null) {
                for (int i = 0; i < log.length(); i++) moves.put(log.optString(i, ""));
            }
            root.put("moves", moves);
            root.put("side", board.optInt("side_to_move", 0) == 0 ? "b" : "w");
            root.put("move_number", board.optInt("move_number", 1));
            String result = board.optString("game_result", "");
            root.put("result", result.isEmpty() ? JSONObject.NULL : result);
            root.put("black_pieces", board.optInt("black_pieces", 0));
            root.put("white_pieces", board.optInt("white_pieces", 0));
            root.put("no_progress_plies", board.optInt("no_progress_plies", 0));
        } catch (Exception error) {
            showMessage(describe(error), true);
        }
        return root;
    }

    private String buildPgn(JSONObject board, Date now, JSONObject info) {
        List<ParsedMove> moves = new ArrayList<>();
        JSONArray log = board.optJSONArray("move_log");
        if (log != null) {
            for (int i = 0; i < log.length(); i++) {
                ParsedMove move = parseMoveLogEntry(log.optString(i, ""));
                if (move != null) moves.add(move);
            }
        }
        String result = pgnResult(board.optString("game_result", ""));
        List<String> tags = new ArrayList<>();
        tags.add(pgnTag("Event", "Taikyoku Shogi - Native Game"));
        tags.add(pgnTag("Site", "Taikyoku Shogi Android GUI"));
        tags.add(pgnTag("Date", pgnDate(now)));
        tags.add(pgnTag("Round", "-"));
        tags.add(pgnTag("White", "?"));
        tags.add(pgnTag("Black", "?"));
        tags.add(pgnTag("Result", result));
        tags.add(pgnTag("Variant", "Taikyoku Shogi"));
        tags.add(pgnTag("BoardSize", "36x36"));
        tags.add(pgnTag("MoveFormat", "piece.from-to"));
        tags.add(pgnTag("Mode", board.optString("mode", "")));
        tags.add(pgnTag("PlyCount", String.valueOf(moves.size())));
        if (info != null) {
            tags.add(pgnTag(
                "Engine",
                info.optString("name", "taikyokushogi") + " " +
                info.optString("version", "")
            ));
        }
        String gameResult = board.optString("game_result", "");
        if (!gameResult.isEmpty()) {
            tags.add(pgnTag("Termination", gameResult.replace('_', ' ')));
        }

        int[] numbers = pgnMoveNumbers(moves, board);
        List<String> parts = new ArrayList<>();
        for (int i = 0; i < moves.size(); i++) {
            ParsedMove move = moves.get(i);
            if ("b".equals(move.side) || i == 0) {
                parts.add(numbers[i] + ("b".equals(move.side) ? "." : "..."));
            }
            parts.add(pgnMoveToken(move));
        }
        parts.add(result);

        StringBuilder header = new StringBuilder();
        for (String tag : tags) {
            if (header.length() > 0) header.append('\n');
            header.append(tag);
        }
        return header + "\n\n" + wrapWords(join(" ", parts), 80) + "\n";
    }

    private static final Pattern MOVE_LOG_RE = Pattern.compile(
        "^(\\d+)\\.\\s+(Black|White):\\s+(\\S+)\\s+\\((\\d+),(\\d+)\\)-\\((\\d+),(\\d+)\\)(\\+)?$"
    );

    private static ParsedMove parseMoveLogEntry(String entry) {
        Matcher match = MOVE_LOG_RE.matcher(entry.trim());
        if (!match.matches()) return null;
        try {
            return new ParsedMove(
                "Black".equals(match.group(2)) ? "b" : "w",
                match.group(3),
                Integer.parseInt(match.group(4)),
                Integer.parseInt(match.group(5)),
                Integer.parseInt(match.group(6)),
                Integer.parseInt(match.group(7)),
                match.group(8) != null
            );
        } catch (RuntimeException error) {
            return null;
        }
    }

    private int[] pgnMoveNumbers(List<ParsedMove> moves, JSONObject board) {
        if (moves.isEmpty()) return new int[0];
        int lastFull = board.optInt("move_number", 1) -
            (board.optInt("side_to_move", 0) == 0 ? 1 : 0);
        int full = lastFull;
        for (int i = 0; i < moves.size() - 1; i++) {
            if ("w".equals(moves.get(i).side)) full--;
        }
        full = Math.max(1, full);
        int[] numbers = new int[moves.size()];
        for (int i = 0; i < moves.size(); i++) {
            numbers[i] = full;
            if ("w".equals(moves.get(i).side)) full++;
        }
        return numbers;
    }

    private String pgnMoveToken(ParsedMove move) {
        return move.piece + "." + squareName(move.fromRow, move.fromCol) + "-" +
            squareName(move.toRow, move.toCol) + (move.promotion ? "+" : "");
    }

    private static String squareName(int row, int col) {
        char file = col < 26
            ? (char) ('a' + col)
            : (char) ('A' + col - 26);
        return file + String.valueOf(row + 1);
    }

    private static String pgnResult(String result) {
        if ("black_wins".equals(result)) return "1-0";
        if ("white_wins".equals(result)) return "0-1";
        if ("draw".equals(result)) return "1/2-1/2";
        return "*";
    }

    private static String pgnDate(Date when) {
        return new SimpleDateFormat("yyyy.MM.dd", Locale.US).format(when);
    }

    private static String pgnTag(String name, String value) {
        String escaped = value.replace("\\", "\\\\").replace("\"", "\\\"");
        return "[" + name + " \"" + escaped + "\"]";
    }

    private static String isoNow(Date when) {
        SimpleDateFormat format = new SimpleDateFormat(
            "yyyy-MM-dd'T'HH:mm:ss.SSS'Z'",
            Locale.US
        );
        format.setTimeZone(TimeZone.getTimeZone("UTC"));
        return format.format(when);
    }

    private static String wrapWords(String text, int width) {
        String[] words = text.split("\\s+");
        StringBuilder out = new StringBuilder();
        String line = "";
        for (String word : words) {
            if (word.isEmpty()) continue;
            if (line.isEmpty()) {
                line = word;
            } else if (line.length() + 1 + word.length() <= width) {
                line += " " + word;
            } else {
                if (out.length() > 0) out.append('\n');
                out.append(line);
                line = word;
            }
        }
        if (!line.isEmpty()) {
            if (out.length() > 0) out.append('\n');
            out.append(line);
        }
        return out.toString();
    }

    private static String gameFileName(Date when, int moveNumber, String format) {
        SimpleDateFormat format0 = new SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US);
        return "taikyoku-game-" + format0.format(when) + "-move-" + moveNumber +
            "." + format;
    }

    // ── Piece index / inspector ──────────────────────────────────────

    private void refreshPiecesList() {
        filteredPieces.clear();
        pieceLabels.clear();
        for (int i = 0; i < allPieces.length(); i++) {
            JSONObject piece = allPieces.optJSONObject(i);
            if (piece == null) continue;
            String abbrev = piece.optString("abbrev", "");
            String name = piece.optString("name", "");
            String kanji = PieceGlyphs.kanji(
                abbrev.startsWith("+") ? abbrev.substring(1) : abbrev
            );
            String haystack = (abbrev + " " + name + " " + kanji).toLowerCase(Locale.ROOT);
            if (!pieceFilter.isEmpty() && !haystack.contains(pieceFilter)) continue;
            filteredPieces.add(piece);
            String label = (kanji.isEmpty() ? "" : kanji + "  ") + abbrev +
                (name.isEmpty() ? "" : "  ·  " + name);
            pieceLabels.add(label);
        }
        ArrayAdapter<String> adapter = new ArrayAdapter<>(
            this,
            android.R.layout.simple_list_item_1,
            pieceLabels
        );
        piecesList.setAdapter(adapter);
    }

    private void showPieceInfo(JSONObject info) {
        boardView.clearInspect();
        inspectedAbbrev = info.optString("abbrev", "");
        inspectSide = 0;
        inspectTitle.setText("Piece Index · " + inspectedAbbrev);
        applyPieceInfo(info);
    }

    private void applyPieceInfo(JSONObject info) {
        String abbrev = info.optString("abbrev", "");
        String name = info.optString("name", "");
        String base = abbrev.startsWith("+") ? abbrev.substring(1) : abbrev;
        String kanji = PieceGlyphs.kanji(base);
        inspectPreview.setPiece(abbrev, inspectSide);
        inspectName.setText(name.isEmpty() ? abbrev : name);
        inspectAbbrev.setText("[" + abbrev + "]");
        inspectValue.setText("value " + info.optInt("value", 0));
        String promotes = info.optString("promotes_to", "");
        setPieceLinks(
            inspectPromotes,
            promotes.isEmpty() ? "no promotion" : "promotes to ",
            promotes.isEmpty() ? new ArrayList<String>() : java.util.Collections.singletonList(promotes)
        );
        List<String> promotedFrom = buildPromotedFrom(abbrev);
        setPieceLinks(inspectPromotedFrom, promotedFrom.isEmpty() ? "—" : "", promotedFrom);
        String betza = info.optString("betza", "");
        inspectBetza.setText(betza.isEmpty() ? "—" : "Betza: " + betza);
        inspectTags.setText(buildPieceTags(info));
        inspectHint.setText("");
        inspectDiagram.setPieceInfo(info, kanji.isEmpty() ? abbrev : kanji);
        inspectDiagram.setPalette(pageTheme);
        inspectDiagram.setContentDescription(name + ": " + buildMovement(info));
        inspectDiagram.setVisibility(View.VISIBLE);

        String movement = buildMovement(info);
        if (movement.isEmpty()) {
            inspectMovement.setVisibility(View.GONE);
        } else {
            inspectMovement.setText(movement);
            inspectMovement.setVisibility(View.VISIBLE);
        }
    }

    private List<String> buildPromotedFrom(String abbrev) {
        List<String> sources = new ArrayList<>();
        for (int i = 0; i < allPieces.length(); i++) {
            JSONObject piece = allPieces.optJSONObject(i);
            if (piece == null || !abbrev.equals(piece.optString("promotes_to", ""))) {
                continue;
            }
            sources.add(piece.optString("abbrev", ""));
        }
        return sources;
    }

    private void setPieceLinks(
        TextView view,
        String prefix,
        List<String> abbreviations
    ) {
        SpannableStringBuilder text = new SpannableStringBuilder(prefix);
        for (int i = 0; i < abbreviations.size(); i++) {
            if (i > 0) text.append(", ");
            final String abbrev = abbreviations.get(i);
            int start = text.length();
            text.append(abbrev);
            text.setSpan(new ClickableSpan() {
                @Override public void onClick(View widget) {
                    JSONObject target = pieceByAbbrev.get(abbrev);
                    if (target != null) showPieceInfo(target);
                }

                @Override public void updateDrawState(TextPaint paint) {
                    paint.setColor(pageTheme == null ? 0xFF4A90D9 : pageTheme.accent2);
                    paint.setUnderlineText(true);
                }
            }, start, text.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        view.setText(text);
        view.setMovementMethod(LinkMovementMethod.getInstance());
        view.setHighlightColor(0x00000000);
    }

    private String buildPieceTags(JSONObject info) {
        List<String> tags = new ArrayList<>();
        if (info.optBoolean("is_royal", false)) tags.add("royal");
        int slides = info.optInt("slide_directions", 0);
        if (slides > 0) tags.add(slides + (slides == 1 ? " slide" : " slides"));
        int jumps = info.optInt("jump_destinations", 0);
        if (jumps > 0) tags.add(jumps + (jumps == 1 ? " jump" : " jumps"));
        int area = info.optInt("area_steps", 0);
        if (area > 0) tags.add("area ×" + area);
        if (info.optBoolean("has_hook", false)) tags.add("hook");
        if (info.optBoolean("has_range_capture", false)) tags.add("range capture");
        if (info.optBoolean("has_igui", false)) tags.add("igui");
        return join(" · ", tags);
    }

    private String buildMovement(JSONObject info) {
        StringBuilder out = new StringBuilder();
        JSONArray slides = info.optJSONArray("slides");
        if (slides != null && slides.length() > 0) {
            List<String> parts = new ArrayList<>();
            for (int i = 0; i < slides.length(); i++) {
                JSONArray entry = slides.optJSONArray(i);
                if (entry == null) continue;
                int direction = entry.optInt(0, 0);
                int range = entry.optInt(1, 0);
                parts.add(directionName(direction) + (range == 0 ? "∞" : String.valueOf(range)));
            }
            out.append("Slides: ").append(join(", ", parts)).append('\n');
        }
        JSONArray jumps = info.optJSONArray("jumps");
        if (jumps != null && jumps.length() > 0) {
            List<String> parts = new ArrayList<>();
            for (int i = 0; i < jumps.length(); i++) {
                JSONArray entry = jumps.optJSONArray(i);
                if (entry == null) continue;
                parts.add("(" + entry.optInt(0, 0) + "," + entry.optInt(1, 0) + ")");
            }
            out.append("Jumps: ").append(join(" ", parts)).append('\n');
        }
        String hook = info.optString("hook", "");
        if (!hook.isEmpty()) out.append("Hook: ").append(hook).append('\n');
        int area = info.optInt("area", 0);
        if (area > 0) out.append("Lion area: ").append(area).append(" step(s)\n");
        JSONArray rangeCapture = info.optJSONArray("range_capture");
        if (rangeCapture != null && rangeCapture.length() > 0) {
            List<String> parts = new ArrayList<>();
            for (int i = 0; i < rangeCapture.length(); i++) {
                parts.add(directionName(rangeCapture.optInt(i, 0)));
            }
            out.append("Range capture: ").append(join(", ", parts)).append('\n');
        }
        if (info.optBoolean("has_igui", false)) {
            out.append("Igui: yes\n");
        }
        if (out.length() > 0 && out.charAt(out.length() - 1) == '\n') {
            out.setLength(out.length() - 1);
        }
        return out.toString();
    }

    private static String directionName(int direction) {
        String[] names = { "N", "NE", "E", "SE", "S", "SW", "W", "NW" };
        return direction >= 0 && direction < names.length ? names[direction] : "?";
    }

    // ── Saved games ──────────────────────────────────────────────────

    private void loadGames() {
        String raw = prefs.getString("games_json", "[]");
        try {
            games = new JSONArray(raw);
        } catch (Exception error) {
            games = new JSONArray();
        }
    }

    private void persistGames() {
        prefs.edit().putString("games_json", games.toString()).apply();
    }

    private void refreshGames() {
        gameLabels.clear();
        gameFilterIndexes.clear();
        String filter = gamesFilter == null
            ? ""
            : gamesFilter.getText().toString().trim().toLowerCase(Locale.ROOT);
        for (int i = 0; i < games.length(); i++) {
            JSONObject game = games.optJSONObject(i);
            if (game == null) continue;
            String name = game.optString("name", "");
            if (!filter.isEmpty() && !name.toLowerCase(Locale.ROOT).contains(filter)) {
                continue;
            }
            gameFilterIndexes.add(i);
            gameLabels.add(name);
        }
        ArrayAdapter<String> adapter = new ArrayAdapter<>(
            this,
            android.R.layout.simple_list_item_1,
            gameLabels
        );
        gamesList.setAdapter(adapter);
        if (selectedGamePosition >= gameLabels.size()) selectedGamePosition = -1;
    }

    private void saveGameToLibrary() {
        if (state == null) {
            showMessage("No position to save", true);
            return;
        }
        String tsfen = state.optString("tsfen", "");
        if (tsfen.isEmpty()) {
            showMessage("The engine returned no TSFEN", true);
            return;
        }
        String name = gamesName.getText().toString().trim();
        if (name.isEmpty()) name = "Current position";
        try {
            boolean replaced = false;
            for (int i = 0; i < games.length(); i++) {
                JSONObject game = games.optJSONObject(i);
                if (game != null && name.equals(game.optString("name", ""))) {
                    game.put("tsfen", tsfen);
                    game.put("saved_at", System.currentTimeMillis());
                    replaced = true;
                    break;
                }
            }
            if (!replaced) {
                JSONObject game = new JSONObject();
                game.put("name", name);
                game.put("tsfen", tsfen);
                game.put("saved_at", System.currentTimeMillis());
                games.put(game);
            }
            persistGames();
            refreshGames();
            showMessage("Saved position “" + name + "”", false);
        } catch (Exception error) {
            showMessage(describe(error), true);
        }
    }

    private void loadSelectedGame() {
        int position = selectedGamePosition;
        if (position < 0 && gamesList.getCount() > 0) position = 0;
        if (position < 0 || position >= gameFilterIndexes.size()) {
            showMessage("Choose a saved position first", true);
            return;
        }
        JSONObject game = games.optJSONObject(gameFilterIndexes.get(position));
        if (game == null) return;
        loadTsfenInternal(game.optString("tsfen", ""));
    }

    private void deleteSelectedGame() {
        int position = selectedGamePosition;
        if (position < 0 && gamesList.getCount() > 0) position = 0;
        if (position < 0 || position >= gameFilterIndexes.size()) {
            showMessage("Choose a saved position first", true);
            return;
        }
        JSONArray next = new JSONArray();
        int remove = gameFilterIndexes.get(position);
        for (int i = 0; i < games.length(); i++) {
            if (i == remove) continue;
            JSONObject game = games.optJSONObject(i);
            if (game != null) next.put(game);
        }
        games = next;
        persistGames();
        refreshGames();
        showMessage("Saved position deleted", false);
    }

    // ── Appearance ───────────────────────────────────────────────────

    private BoardTheme resolveTheme(String id) {
        BoardTheme custom = findCustomTheme(id);
        if (custom != null) return custom;
        return BoardTheme.resolve(id);
    }

    /**
     * Rebuild the theme list, the toolbar swatch/button and the Appearance
     * gallery. Themes are chosen by tapping a colour card, never by a
     * check-mark menu, and the active card is marked with an accent ring.
     */
    private void refreshThemeControls() {
        themeIds = new ArrayList<>();
        themeList = new ArrayList<>();
        for (BoardTheme theme : BoardTheme.builtins()) {
            themeIds.add(theme.id);
            themeList.add(theme);
        }
        for (BoardTheme theme : customThemes) {
            themeIds.add(theme.id);
            themeList.add(theme);
        }
        BoardTheme active = findListedTheme(themeId);
        if (themeSelect != null) {
            if (active != null) {
                themeSelect.setText(active.name);
                themeSelect.setContentDescription("Theme: " + active.name);
            }
        }
        if (themeSwatch != null) {
            int first = active == null ? 0xFFD8B87A : active.color("boardLight");
            int second = active == null ? 0xFFD1AE6D : active.color("boardDark");
            GradientDrawable swatch = new GradientDrawable(
                GradientDrawable.Orientation.LEFT_RIGHT,
                new int[] { first, second }
            );
            swatch.setCornerRadius(dp(4));
            swatch.setStroke(
                dp(1),
                pageTheme == null ? 0xFF808080 : pageTheme.border
            );
            themeSwatch.setBackgroundDrawable(swatch);
            themeSwatch.setContentDescription(
                active == null ? "Theme colours" : active.name + " theme colours"
            );
            UiTheme.preserve(themeSwatch);
        }
        rebuildThemeGallery();
    }

    private BoardTheme findListedTheme(String id) {
        int index = themeIds.indexOf(id);
        if (index >= 0 && index < themeList.size()) return themeList.get(index);
        return null;
    }

    private void rebuildThemeGallery() {
        LinearLayout gallery = (LinearLayout) findViewById(R.id.theme_gallery);
        if (gallery == null || themeList.isEmpty()) return;
        gallery.removeAllViews();
        gallery.setContentDescription(getString(R.string.theme_gallery_description));
        addThemeRows(gallery, themeGalleryColumns(), null);
    }

    /** Card columns adapt to the screen so phones get 3 and tablets up to 6. */
    private int themeGalleryColumns() {
        float density = Math.max(1f, getResources().getDisplayMetrics().density);
        float widthDp = getResources().getDisplayMetrics().widthPixels / density;
        int columns = Math.round(widthDp / 96f);
        return Math.max(3, Math.min(6, columns));
    }

    private void addThemeRows(
        LinearLayout container,
        int columns,
        final AlertDialog[] dismiss
    ) {
        LinearLayout row = null;
        for (int i = 0; i < themeList.size(); i++) {
            if (i % columns == 0) {
                row = new LinearLayout(this);
                row.setOrientation(LinearLayout.HORIZONTAL);
                LinearLayout.LayoutParams rowParams = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT
                );
                if (i > 0) rowParams.topMargin = dp(4);
                container.addView(row, rowParams);
            }
            View card = createThemeCard(themeList.get(i), dismiss);
            LinearLayout.LayoutParams cardParams = new LinearLayout.LayoutParams(
                0,
                LinearLayout.LayoutParams.WRAP_CONTENT,
                1f
            );
            cardParams.setMargins(dp(3), dp(2), dp(3), dp(2));
            row.addView(card, cardParams);
        }
        int remainder = themeList.size() % columns;
        if (row != null && remainder != 0) {
            for (int i = remainder; i < columns; i++) {
                View spacer = new View(this);
                row.addView(spacer, new LinearLayout.LayoutParams(0, dp(1), 1f));
            }
        }
    }

    private View createThemeCard(final BoardTheme theme, final AlertDialog[] dismiss) {
        boolean active = theme.id.equals(themeId);
        int fill;
        int border;
        if (pageTheme == null) {
            fill = active ? 0xFF2A2C3A : 0xFF14141F;
            border = active ? 0xFF6FA8FF : 0xFF3A3D4D;
        } else {
            fill = active
                ? BoardTheme.mix(pageTheme.bg, pageTheme.accent, 0.14f)
                : pageTheme.bg;
            border = active ? pageTheme.accent : pageTheme.border;
        }

        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setGravity(android.view.Gravity.CENTER_HORIZONTAL);
        card.setPadding(dp(4), dp(4), dp(4), dp(4));
        card.setClickable(true);
        card.setFocusable(true);
        card.setContentDescription(
            (active ? "Selected theme: " : "Use theme: ") + theme.name
        );
        GradientDrawable background = new GradientDrawable();
        background.setColor(fill);
        background.setCornerRadius(dp(6));
        background.setStroke(active ? dp(2) : dp(1), border);
        card.setBackgroundDrawable(background);
        UiTheme.preserve(card);

        // 3×2 miniature: board colours, canvas, pieces and highlight colour.
        LinearLayout preview = new LinearLayout(this);
        preview.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable frame = new GradientDrawable();
        frame.setColor(android.graphics.Color.TRANSPARENT);
        frame.setCornerRadius(dp(3));
        frame.setStroke(dp(1), pageTheme == null ? 0xFF3A3D4D : pageTheme.border);
        preview.setBackgroundDrawable(frame);
        UiTheme.preserve(preview);
        int[][] cells = {
            {
                theme.color("boardLight"),
                theme.color("boardDark"),
                theme.color("bg"),
            },
            {
                theme.color("pieceLight"),
                theme.color("pieceDark"),
                theme.color("select"),
            },
        };
        for (int[] line : cells) {
            LinearLayout previewRow = new LinearLayout(this);
            previewRow.setOrientation(LinearLayout.HORIZONTAL);
            preview.addView(previewRow, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                0,
                1f
            ));
            for (int color : line) {
                View cell = new View(this);
                cell.setBackgroundColor(color);
                previewRow.addView(cell, new LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    1f
                ));
            }
        }
        card.addView(preview, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            dp(30)
        ));

        TextView name = new TextView(this);
        name.setText(theme.name);
        name.setTextSize(9f);
        name.setSingleLine(true);
        name.setEllipsize(android.text.TextUtils.TruncateAt.END);
        name.setGravity(android.view.Gravity.CENTER);
        name.setPadding(0, dp(3), 0, 0);
        name.setTextColor(pageTheme == null ? 0xFFB0B4C4 : pageTheme.muted);
        card.addView(name);

        card.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                if (dismiss != null && dismiss[0] != null) dismiss[0].dismiss();
                selectTheme(theme.id);
            }
        });
        return card;
    }

    private void selectTheme(String id) {
        int index = themeIds.indexOf(id);
        if (index < 0 || index >= themeList.size()) return;
        themeId = id;
        currentTheme = themeList.get(index);
        savePrefs();
        refreshThemeControls();
        applyActiveTheme();
    }

    private void showThemePickerDialog() {
        final AlertDialog[] holder = new AlertDialog[1];
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(dp(10), dp(4), dp(10), dp(4));
        addThemeRows(root, themeGalleryColumns(), holder);
        ScrollView scroll = new ScrollView(this);
        scroll.addView(root);
        AlertDialog dialog = new AlertDialog.Builder(this)
            .setTitle(R.string.theme_picker_title)
            .setView(scroll)
            .setNegativeButton(android.R.string.cancel, null)
            .create();
        holder[0] = dialog;
        dialog.show();
    }

    private void applyActiveTheme() {
        if (currentTheme == null) currentTheme = BoardTheme.resolve("auto");
        PageTheme page = PageTheme.resolve(currentTheme.scheme, this);
        if (page.light != baseLight) {
            // Holo widgets and dialogs are chosen before inflation, so a
            // light/dark page switch needs a fresh activity. The engine state
            // is process-wide, so the game survives the recreation.
            baseLight = page.light;
            savePrefs();
            ui.post(new Runnable() {
                @Override public void run() {
                    recreate();
                }
            });
            return;
        }
        pageTheme = page;
        boardView.applyTheme(currentTheme);
        if (inspectPreview != null) inspectPreview.setPalette(currentTheme);
        if (inspectDiagram != null) inspectDiagram.setPalette(pageTheme);
        syncingStyle = true;
        boardStyleSelect.setSelection(currentTheme.boardStyle);
        pieceStyleSelect.setSelection(currentTheme.pieceStyle);
        syncingStyle = false;
        View deleteTheme = findViewById(R.id.theme_delete);
        if (deleteTheme != null) {
            boolean custom = !BoardTheme.isBuiltin(themeId);
            deleteTheme.setEnabled(custom);
            deleteTheme.setAlpha(custom ? 1f : 0.45f);
        }
        applyPageTheme();
        if (themeMessage != null) {
            themeMessage.setText("Theme: " + currentTheme.name);
        }
        // The gallery previews and toolbar swatch must use the page palette of
        // the theme that was just applied, not the previous one.
        refreshThemeControls();
    }

    /** Repaint the native chrome with the active web theme's page scheme. */
    private void applyPageTheme() {
        if (pageTheme == null) return;
        getWindow().setBackgroundDrawable(new ColorDrawable(pageTheme.bg));
        View content = findViewById(android.R.id.content);
        if (content != null) UiTheme.apply(this, content, pageTheme);
        if (mainScroll != null) mainScroll.setBackgroundColor(pageTheme.bg);
        if (evalBarView != null) evalBarView.setPalette(pageTheme);
        if (scoreChartView != null) scoreChartView.setPalette(pageTheme);
        // UiTheme.apply() repaints every button with the neutral style, so
        // re-assert the accent fill on the active toggles.
        updateToggleLabels();
    }

    private void editTheme(BoardTheme edited) {
        boolean alreadyEdited = edited.id.startsWith("custom-");
        BoardTheme custom = alreadyEdited
            ? edited
            : edited.renamed(
                "custom-" + edited.id,
                edited.name + " (custom)"
            );
        upsertCustomTheme(custom);
        persistCustomThemes();
        themeId = custom.id;
        currentTheme = custom;
        savePrefs();
        refreshThemeControls();
        applyActiveTheme();
        setThemeMessage("Theme updated.");
    }

    private boolean importTheme(BoardTheme theme) {
        if (BoardTheme.isBuiltin(theme.id)) {
            setThemeMessage("That id belongs to a built-in theme; choose another.", true);
            return false;
        }
        upsertCustomTheme(theme);
        persistCustomThemes();
        themeId = theme.id;
        currentTheme = theme;
        savePrefs();
        refreshThemeControls();
        applyActiveTheme();
        setThemeMessage("Loaded theme “" + theme.name + "”.");
        return true;
    }

    private void deleteCurrentTheme() {
        if (BoardTheme.isBuiltin(themeId)) {
            setThemeMessage("Select a custom theme to delete.", true);
            return;
        }
        for (int i = 0; i < customThemes.size(); i++) {
            if (customThemes.get(i).id.equals(themeId)) {
                customThemes.remove(i);
                persistCustomThemes();
                themeId = "auto";
                currentTheme = BoardTheme.resolve("auto");
                savePrefs();
                refreshThemeControls();
                applyActiveTheme();
                setThemeMessage("Custom theme deleted.");
                return;
            }
        }
        setThemeMessage("Select a custom theme to delete.", true);
    }

    private void setThemeMessage(String text) {
        setThemeMessage(text, false);
    }

    @SuppressWarnings("deprecation")
    private void setThemeMessage(String text, boolean error) {
        if (themeMessage == null) return;
        themeMessage.setTextColor(
            pageTheme == null
                ? getResources().getColor(error ? R.color.warn : R.color.ok)
                : (error ? pageTheme.warn : pageTheme.ok)
        );
        themeMessage.setText(text);
    }

    private void showColorsDialog() {
        final AlertDialog[] holder = new AlertDialog[1];
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(dp(10), 0, dp(10), dp(4));
        addColorGroup(root, R.string.colors_board, new String[] {
            "boardLight", "boardDark", "bg", "grid",
        }, holder);
        addColorGroup(root, R.string.colors_pieces, new String[] {
            "pieceLight", "pieceDark", "pieceInk", "promotedInk", "pieceBorder",
        }, holder);
        addColorGroup(root, R.string.colors_highlights, new String[] {
            "select", "coord", "legalEmpty", "legalCapture", "lastMove",
            "hover", "inspect",
        }, holder);
        ScrollView scroll = new ScrollView(this);
        scroll.addView(root);
        AlertDialog dialog = new AlertDialog.Builder(this)
            .setTitle("Theme colours")
            .setView(scroll)
            .setNegativeButton(android.R.string.cancel, null)
            .create();
        holder[0] = dialog;
        dialog.show();
    }

    /** One titled swatch section in the colour editor. */
    private void addColorGroup(
        LinearLayout root,
        int titleRes,
        String[] keys,
        final AlertDialog[] dismiss
    ) {
        TextView title = new TextView(this);
        title.setText(titleRes);
        title.setTextSize(10f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setAllCaps(true);
        title.setTextColor(pageTheme == null ? 0xFF8FB4FF : pageTheme.accent2);
        title.setPadding(dp(2), dp(10), dp(2), dp(3));
        root.addView(title);
        for (String key : keys) root.addView(createColorRow(key, dismiss));
    }

    /** A tappable colour row: live swatch, name and exact CSS value. */
    private View createColorRow(final String key, final AlertDialog[] dismiss) {
        final int value = currentTheme.color(key);
        int surface = pageTheme == null ? 0xFF14141F : pageTheme.bg;
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(android.view.Gravity.CENTER_VERTICAL);
        row.setPadding(dp(6), dp(6), dp(6), dp(6));
        row.setMinimumHeight(dp(44));
        row.setClickable(true);
        row.setFocusable(true);
        TypedValue selectable = new TypedValue();
        getTheme().resolveAttribute(
            android.R.attr.selectableItemBackground,
            selectable,
            true
        );
        if (selectable.resourceId != 0) {
            row.setBackgroundResource(selectable.resourceId);
        }
        row.setContentDescription(
            BoardTheme.colorLabel(key) + " " + BoardTheme.hex(value) +
            ". Tap to edit."
        );

        View swatch = new View(this);
        GradientDrawable fill = new GradientDrawable();
        fill.setColor(compositeOver(value, surface));
        fill.setCornerRadius(dp(4));
        fill.setStroke(dp(1), pageTheme == null ? 0xFF3A3D4D : pageTheme.border);
        swatch.setBackgroundDrawable(fill);
        row.addView(swatch, new LinearLayout.LayoutParams(dp(24), dp(24)));

        TextView label = new TextView(this);
        label.setText(BoardTheme.colorLabel(key));
        label.setTextSize(12f);
        label.setTextColor(pageTheme == null ? 0xFFE0E0E0 : pageTheme.text);
        LinearLayout.LayoutParams labelParams = new LinearLayout.LayoutParams(
            0,
            LinearLayout.LayoutParams.WRAP_CONTENT,
            1f
        );
        labelParams.leftMargin = dp(10);
        row.addView(label, labelParams);

        TextView hex = new TextView(this);
        hex.setText(BoardTheme.hex(value));
        hex.setTextSize(11f);
        hex.setTypeface(Typeface.MONOSPACE);
        hex.setTextColor(pageTheme == null ? 0xFF8A8FA8 : pageTheme.muted);
        row.addView(hex);

        row.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                if (dismiss != null && dismiss[0] != null) dismiss[0].dismiss();
                promptColor(key);
            }
        });
        return row;
    }

    /** Flatten a translucent highlight over the panel so its swatch is visible. */
    private int compositeOver(int color, int background) {
        int alpha = (color >>> 24) & 0xFF;
        if (alpha == 0xFF) return color;
        float t = alpha / 255f;
        int r = Math.round(
            ((color >>> 16) & 0xFF) * t +
            ((background >>> 16) & 0xFF) * (1f - t)
        );
        int g = Math.round(
            ((color >>> 8) & 0xFF) * t +
            ((background >>> 8) & 0xFF) * (1f - t)
        );
        int b = Math.round(
            (color & 0xFF) * t +
            (background & 0xFF) * (1f - t)
        );
        return 0xFF000000 | (r << 16) | (g << 8) | b;
    }

    private void promptColor(final String key) {
        final EditText input = new EditText(this);
        input.setSingleLine(true);
        input.setText(BoardTheme.hex(currentTheme.color(key)));
        input.setInputType(InputType.TYPE_CLASS_TEXT);
        input.setTextColor(pageTheme == null ? 0xFFE0E0E0 : pageTheme.text);
        input.setHintTextColor(pageTheme == null ? 0xFF8A8FA8 : pageTheme.muted);
        input.setHint("#rrggbb, #rrggbbaa, rgb(), rgba(), colour name");
        int pad = dp(12);
        input.setPadding(pad, pad, pad, pad);

        new AlertDialog.Builder(this)
            .setTitle(BoardTheme.colorLabel(key))
            .setView(input)
            .setPositiveButton("Apply", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    Integer color = BoardTheme.parseThemeColor(
                        input.getText().toString()
                    );
                    if (color == null) {
                        setThemeMessage("Invalid CSS colour.", true);
                        return;
                    }
                    editTheme(currentTheme.withColor(key, color));
                    setThemeMessage(BoardTheme.colorLabel(key) + " updated.");
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void showThemeLoadDialog() {
        final EditText input = new EditText(this);
        input.setSingleLine(false);
        input.setMinLines(6);
        input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        input.setText(currentTheme.toJson());
        input.setTextColor(pageTheme == null ? 0xFFE0E0E0 : pageTheme.text);
        input.setHintTextColor(pageTheme == null ? 0xFF8A8FA8 : pageTheme.muted);
        input.setTextSize(11f);
        int pad = dp(12);
        input.setPadding(pad, pad, pad, pad);

        new AlertDialog.Builder(this)
            .setTitle("Load / share a theme")
            .setView(input)
            .setPositiveButton("Load JSON", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    BoardTheme theme = BoardTheme.fromJson(input.getText().toString());
                    if (theme == null) {
                        setThemeMessage("That JSON is not a valid theme.", true);
                        return;
                    }
                    importTheme(theme);
                }
            })
            .setNeutralButton("Pick file", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    Intent intent = new Intent(Intent.ACTION_GET_CONTENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("application/json");
                    startActivityForResult(intent, REQ_THEME_FILE);
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void showHelp() {
        new AlertDialog.Builder(this)
            .setTitle("Controls & shortcuts")
            .setMessage(getString(R.string.help_body))
            .setPositiveButton("Close", null)
            .show();
    }

    private void showAbout() {
        new AlertDialog.Builder(this)
            .setTitle(R.string.about_title)
            .setMessage(getString(R.string.about_body))
            .setPositiveButton("Close", null)
            .show();
    }

    // ── File / clipboard helpers ─────────────────────────────────────

    private void saveTextFile(String name, String mime, String content) {
        pendingExportName = name;
        pendingExportMime = mime;
        pendingExportContent = content;
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(mime);
        intent.putExtra(Intent.EXTRA_TITLE, name);
        startActivityForResult(intent, REQ_EXPORT_FILE);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != RESULT_OK || data == null || data.getData() == null) return;
        Uri uri = data.getData();
        if (requestCode == REQ_THEME_FILE) {
            String json = readText(uri);
            BoardTheme theme = BoardTheme.fromJson(json);
            if (theme == null) {
                setThemeMessage("That file is not a valid theme.", true);
                return;
            }
            if (importTheme(theme)) {
                setThemeMessage("Loaded theme “" + theme.name + "” from file.");
            }
        } else if (requestCode == REQ_EXPORT_FILE) {
            try (OutputStream out = getContentResolver().openOutputStream(uri)) {
                if (out == null) throw new IllegalStateException("No output stream");
                out.write(pendingExportContent.getBytes("UTF-8"));
                out.flush();
                showMessage("Saved " + pendingExportName, false);
            } catch (Exception error) {
                showMessage("Could not save file: " + describe(error), true);
            } finally {
                pendingExportName = null;
                pendingExportMime = null;
                pendingExportContent = null;
            }
        }
    }

    private String readText(Uri uri) {
        StringBuilder out = new StringBuilder();
        try (InputStream in = getContentResolver().openInputStream(uri)) {
            if (in == null) return "";
            BufferedReader reader = new BufferedReader(new InputStreamReader(in, "UTF-8"));
            String line;
            while ((line = reader.readLine()) != null) out.append(line).append('\n');
        } catch (Exception error) {
            showMessage("Could not read file: " + describe(error), true);
        }
        return out.toString();
    }

    private void copyText(String label, String text) {
        ClipboardManager manager = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (manager != null) {
            manager.setPrimaryClip(ClipData.newPlainText(label, text));
        }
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
        if (startGameButton.getVisibility() == View.VISIBLE) {
            startGameButton.setEnabled(true);
        }
        updateAnalysisButtons();
    }

    private void updateStateButtons() {
        boolean enabled = !busy;
        analysisStartButton.setEnabled(enabled && !analysisActive);
        analysisStopButton.setEnabled(enabled && analysisActive);
    }

    @SuppressWarnings("deprecation")
    private void showMessage(String text, boolean error) {
        String value = text == null ? "" : text;
        int color = pageTheme == null
            ? getResources().getColor(error ? R.color.err : R.color.muted)
            : (error ? pageTheme.err : pageTheme.muted);
        messageView.setTextColor(color);
        messageView.setText(value);
        if (statusMsgView != null) {
            statusMsgView.setTextColor(color);
            statusMsgView.setText(value);
        }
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

    private String moveKey(JSONObject move) {
        JSONArray from = move.optJSONArray("from");
        JSONArray to = move.optJSONArray("to");
        return (from == null ? "?" : from.optInt(0, 0) + "," + from.optInt(1, 0)) +
            "→" + (to == null ? "?" : to.optInt(0, 0) + "," + to.optInt(1, 0)) +
            ":" + move.optBoolean("promotion", false) +
            ":" + move.optInt("mid_sq", -1);
    }

    private String moveLabel(JSONObject move) {
        JSONArray from = move.optJSONArray("from");
        JSONArray to = move.optJSONArray("to");
        StringBuilder out = new StringBuilder();
        if (from != null) {
            out.append('(').append(from.optInt(0, 0)).append(',')
                .append(from.optInt(1, 0)).append(")→");
        }
        if (to != null) {
            out.append('(').append(to.optInt(0, 0)).append(',')
                .append(to.optInt(1, 0)).append(')');
        }
        if (move.optBoolean("promotion", false)) out.append('+');
        if (move.optBoolean("is_igui", false)) out.append(" igui");
        return out.toString();
    }

    private static String join(String separator, List<String> values) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < values.size(); i++) {
            if (i > 0) out.append(separator);
            out.append(values.get(i));
        }
        return out.toString();
    }

    private static String formatNumber(long value) {
        return String.format(Locale.US, "%,d", value);
    }

    private static String formatScore(int value) {
        return value > 0 ? "+" + value : String.valueOf(value);
    }

    /** Compact node counts, matching the web `formatNodes` helper. */
    private static String formatNodes(long nodes) {
        if (nodes >= 1_000_000L) {
            return String.format(Locale.US, "%.1fM", nodes / 1_000_000.0);
        }
        if (nodes >= 1_000L) {
            return String.format(Locale.US, "%.1fk", nodes / 1_000.0);
        }
        return String.valueOf(nodes);
    }

    private static String pretty(JSONObject value) {
        try {
            return value.toString(2);
        } catch (Exception error) {
            return value.toString();
        }
    }

    private static int parseInt(String value, int fallback) {
        try {
            return Integer.parseInt(value.trim());
        } catch (RuntimeException error) {
            return fallback;
        }
    }

    private static int indexOf(String[] values, String target) {
        for (int i = 0; i < values.length; i++) {
            if (values[i].equals(target)) return i;
        }
        return 0;
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private static String describe(Throwable error) {
        String message = error.getMessage();
        return error.getClass().getSimpleName() +
            (message == null ? "" : ": " + message);
    }

    private static final class ParsedMove {
        final String side;
        final String piece;
        final int fromRow;
        final int fromCol;
        final int toRow;
        final int toCol;
        final boolean promotion;

        ParsedMove(
            String side,
            String piece,
            int fromRow,
            int fromCol,
            int toRow,
            int toCol,
            boolean promotion
        ) {
            this.side = side;
            this.piece = piece;
            this.fromRow = fromRow;
            this.fromCol = fromCol;
            this.toRow = toRow;
            this.toCol = toCol;
            this.promotion = promotion;
        }
    }

    @Override
    protected void onDestroy() {
        ui.removeCallbacksAndMessages(null);
        if (boardView != null) boardView.setListener(null);
        super.onDestroy();
    }
}
