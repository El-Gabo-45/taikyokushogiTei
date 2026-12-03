package com.elgabo45.taikyokushogi;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.drawable.ColorDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.TextView;
import android.widget.Toast;

import com.elgabo45.taikyokushogi.bridge.NativeBridge;

import org.json.JSONObject;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Legacy Android shell around the *same* web frontend the browser/WASM build
 * uses. The APK serves web/dist from its assets under a synthetic HTTPS origin
 * and exposes the native Rust router through a small JNI bridge, so the UI,
 * controls, panels and behaviour are identical to the web version.
 */
public final class MainActivity extends Activity {
    private static final String TAG = "TaikyokuLegacy";
    private static final String HOST = "appassets.androidplatform.net";
    private static final String ORIGIN = "https://" + HOST + "/";
    private static final int FILE_CHOOSER_REQUEST = 4101;
    private static final int BACKGROUND_COLOR = Color.rgb(0x1a, 0x1a, 0x2e);

    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private final Object engineLock = new Object();
    /** Runs JNI requests off the WebView thread (AI searches can take seconds). */
    private final ExecutorService nativeExecutor = Executors.newCachedThreadPool();

    private WebView webView;
    private TextView fatalView;
    private ValueCallback<Uri[]> filePathCallback;

    private boolean engineReady;
    private String engineError;

    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().setBackgroundDrawable(new ColorDrawable(BACKGROUND_COLOR));

        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(BACKGROUND_COLOR);

        webView = new WebView(this);
        webView.setBackgroundColor(BACKGROUND_COLOR);
        webView.setOverScrollMode(View.OVER_SCROLL_NEVER);
        root.addView(
            webView,
            new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        );

        fatalView = new TextView(this);
        fatalView.setBackgroundColor(BACKGROUND_COLOR);
        fatalView.setTextColor(Color.rgb(0xe0, 0xe0, 0xe0));
        fatalView.setTextSize(16);
        fatalView.setPadding(32, 32, 32, 32);
        fatalView.setVisibility(View.GONE);
        fatalView.setTypeface(android.graphics.Typeface.MONOSPACE);
        root.addView(
            fatalView,
            new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        );

        setContentView(root);
        configureWebView();

        // Warm up the native engine off the UI thread. The bridge also calls
        // ensureEngine(), so the first request waits instead of racing this.
        new Thread(
            new Runnable() {
                @Override public void run() {
                    if (!ensureEngine()) {
                        final String message = engineError;
                        mainHandler.post(new Runnable() {
                            @Override public void run() {
                                showFatal(
                                    "The native Rust engine could not start.\n\n" +
                                    (message == null ? "" : message)
                                );
                            }
                        });
                    }
                }
            },
            "taikyoku-engine-init"
        ).start();

        if (savedInstanceState == null) {
            webView.loadUrl(ORIGIN + "index.html");
        } else {
            webView.restoreState(savedInstanceState);
        }
    }

    // ── WebView setup ────────────────────────────────────────────────

    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    private void configureWebView() {
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setDatabaseEnabled(true);
        settings.setLoadWithOverviewMode(true);
        settings.setUseWideViewPort(true);
        settings.setSupportZoom(false);
        settings.setBuiltInZoomControls(false);
        settings.setDisplayZoomControls(false);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(true);
        settings.setJavaScriptCanOpenWindowsAutomatically(false);
        settings.setMediaPlaybackRequiresUserGesture(false);
        if (Build.VERSION.SDK_INT >= 21) {
            settings.setMixedContentMode(
                WebSettings.MIXED_CONTENT_NEVER_ALLOW
            );
        }

        webView.addJavascriptInterface(new Bridge(), "TaikyokuAndroid");

        if (Build.VERSION.SDK_INT >= 21) {
            webView.setWebViewClient(new AssetClient21());
            webView.setWebChromeClient(new ChromeClient21());
        } else {
            webView.setWebViewClient(new AssetClient());
            webView.setWebChromeClient(new ChromeClient());
        }
    }

    // ── Native engine bridge ─────────────────────────────────────────

    /** Initialise once; concurrent bridge calls block here instead of racing. */
    private boolean ensureEngine() {
        synchronized (engineLock) {
            if (engineReady) return true;
            if (engineError != null) return false;
            try {
                engineReady = NativeBridge.initialize();
                if (!engineReady) {
                    engineError = "NativeBridge.initialize() returned false";
                }
            } catch (Throwable error) {
                engineError = error.getClass().getSimpleName() +
                    (error.getMessage() == null ? "" : ": " + error.getMessage());
            }
            return engineReady;
        }
    }

    private static String errorEnvelope(String message) {
        JSONObject body = new JSONObject();
        try {
            body.put("error", message);
        } catch (Exception ignored) {
            // JSONObject only throws for non-finite numbers; a string is safe.
        }
        JSONObject envelope = new JSONObject();
        try {
            envelope.put("ok", false);
            envelope.put("status", 500);
            envelope.put("body", body);
        } catch (Exception ignored) {
            return "{\"ok\":false,\"status\":500,\"body\":{\"error\":\"native bridge error\"}}";
        }
        return envelope.toString();
    }

    /** Run one API call on the native router and serialise the envelope. */
    private String handleRequest(String method, String path, String body) {
        if (!ensureEngine()) {
            return errorEnvelope(
                "Native engine unavailable" +
                (engineError == null ? "" : ": " + engineError)
            );
        }
        try {
            return NativeBridge.request(
                method == null ? "GET" : method,
                path == null ? "/api/health" : path,
                body == null ? "" : body
            );
        } catch (Throwable error) {
            return errorEnvelope(error.toString());
        }
    }

    /** Methods visible as `window.TaikyokuAndroid` in the web page. */
    public final class Bridge {
        /**
         * Asynchronous request used by the web transport: returns immediately,
         * then evaluates `__taikyokuBridgeResolve(id, envelope)` on the UI
         * thread. This keeps the page responsive during AI searches.
         */
        @JavascriptInterface
        public void requestAsync(
            final String id,
            final String method,
            final String path,
            final String body
        ) {
            try {
                nativeExecutor.execute(new Runnable() {
                    @Override public void run() {
                        final String result = handleRequest(method, path, body);
                        mainHandler.post(new Runnable() {
                            @Override public void run() {
                                WebView view = webView;
                                if (view == null) return;
                                String script =
                                    "window.__taikyokuBridgeResolve(" +
                                    JSONObject.quote(id) + "," +
                                    JSONObject.quote(result) + ");";
                                view.evaluateJavascript(script, null);
                            }
                        });
                    }
                });
            } catch (RuntimeException error) {
                // The activity is going away and the executor was shut down;
                // there is no page left to answer.
                Log.w(TAG, "native request rejected", error);
            }
        }

        /** Synchronous compatibility form (older shells, harnesses). */
        @JavascriptInterface
        public String request(String method, String path, String body) {
            return handleRequest(method, path, body);
        }

        @JavascriptInterface
        public boolean saveText(String filename, String mime, String contents) {
            return MainActivity.this.saveText(filename, contents);
        }

        @JavascriptInterface
        public boolean copyText(String text) {
            ClipboardManager clipboard = (ClipboardManager) getSystemService(
                Context.CLIPBOARD_SERVICE
            );
            if (clipboard == null) return false;
            clipboard.setPrimaryClip(
                ClipData.newPlainText("Taikyoku Shogi Tei", text)
            );
            return true;
        }

        @JavascriptInterface
        public String platform() {
            return "Android " + Build.VERSION.RELEASE + " (" + Build.CPU_ABI + ")";
        }
    }

    // ── Saving exported games ────────────────────────────────────────

    private boolean saveText(String filename, String contents) {
        String safe = filename == null ? "taikyoku.txt" : filename;
        safe = safe.replaceAll("[^A-Za-z0-9._-]", "_");
        if (safe.isEmpty()) safe = "taikyoku.txt";
        try {
            File dir = getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS);
            if (dir == null) dir = new File(getFilesDir(), "downloads");
            if (!dir.exists() && !dir.mkdirs()) return false;
            File output = new File(dir, safe);
            FileOutputStream stream = new FileOutputStream(output);
            try {
                stream.write(contents.getBytes(StandardCharsets.UTF_8));
            } finally {
                stream.close();
            }
            final String path = output.getAbsolutePath();
            mainHandler.post(new Runnable() {
                @Override public void run() {
                    Toast.makeText(
                        MainActivity.this,
                        "Saved " + path,
                        Toast.LENGTH_LONG
                    ).show();
                }
            });
            return true;
        } catch (Exception error) {
            Log.w(TAG, "could not save " + safe, error);
            return false;
        }
    }

    // ── Asset serving ────────────────────────────────────────────────

    private boolean serveable(Uri uri) {
        return uri != null &&
            "https".equals(uri.getScheme()) &&
            HOST.equals(uri.getHost());
    }

    private WebResourceResponse serve(Uri uri) {
        String path = uri.getPath();
        if (path == null || path.isEmpty() || "/".equals(path)) {
            path = "/index.html";
        }
        if (path.startsWith("/")) path = path.substring(1);
        try {
            InputStream stream = getAssets().open(path);
            String mime = mimeType(path);
            String encoding = isText(path) ? "utf-8" : null;
            return new WebResourceResponse(mime, encoding, stream);
        } catch (IOException missing) {
            return missing(path);
        }
    }

    private static WebResourceResponse missing(String path) {
        byte[] empty = new byte[0];
        if (Build.VERSION.SDK_INT >= 21) {
            return new WebResourceResponse(
                "text/plain",
                "utf-8",
                404,
                "Not Found",
                Collections.<String, String>emptyMap(),
                new ByteArrayInputStream(empty)
            );
        }
        return new WebResourceResponse(
            "text/plain",
            "utf-8",
            new ByteArrayInputStream(empty)
        );
    }

    private static boolean isText(String path) {
        return path.endsWith(".html") ||
            path.endsWith(".htm") ||
            path.endsWith(".js") ||
            path.endsWith(".mjs") ||
            path.endsWith(".css") ||
            path.endsWith(".json") ||
            path.endsWith(".map") ||
            path.endsWith(".svg") ||
            path.endsWith(".xml") ||
            path.endsWith(".txt");
    }

    private static String mimeType(String path) {
        if (path.endsWith(".js") || path.endsWith(".mjs")) return "text/javascript";
        if (path.endsWith(".css")) return "text/css";
        if (path.endsWith(".html") || path.endsWith(".htm")) return "text/html";
        if (path.endsWith(".json") || path.endsWith(".map")) return "application/json";
        if (path.endsWith(".wasm")) return "application/wasm";
        if (path.endsWith(".svg")) return "image/svg+xml";
        if (path.endsWith(".png")) return "image/png";
        if (path.endsWith(".jpg") || path.endsWith(".jpeg")) return "image/jpeg";
        if (path.endsWith(".webp")) return "image/webp";
        if (path.endsWith(".gif")) return "image/gif";
        if (path.endsWith(".ico")) return "image/x-icon";
        if (path.endsWith(".woff2")) return "font/woff2";
        if (path.endsWith(".woff")) return "font/woff";
        if (path.endsWith(".ttf")) return "font/ttf";
        if (path.endsWith(".xml")) return "application/xml";
        if (path.endsWith(".txt")) return "text/plain";
        return "application/octet-stream";
    }

    /** Open external links in the real browser, never inside the trusted shell. */
    private boolean handleExternal(String url) {
        Uri uri = Uri.parse(url);
        if (serveable(uri)) return false;
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, uri));
        } catch (Exception ignored) {
            // No browser/activity for this scheme: keep the game where it is.
        }
        return true;
    }

    /** API 19 client (no WebResourceRequest yet). */
    private class AssetClient extends WebViewClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, String url) {
            Uri uri = Uri.parse(url);
            if (!serveable(uri)) return null;
            return serve(uri);
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView view, String url) {
            return handleExternal(url);
        }
    }

    /** API 21+ client: same behaviour with request objects and headers. */
    private final class AssetClient21 extends AssetClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(
            WebView view,
            WebResourceRequest request
        ) {
            Uri uri = request.getUrl();
            if (!serveable(uri)) return null;
            return serve(uri);
        }

        @Override
        public boolean shouldOverrideUrlLoading(
            WebView view,
            WebResourceRequest request
        ) {
            return handleExternal(request.getUrl().toString());
        }
    }

    /** Console + file input support. */
    private static class ChromeClient extends WebChromeClient {
        @Override
        public boolean onConsoleMessage(android.webkit.ConsoleMessage message) {
            Log.d(TAG, message.message() + " (" + message.sourceId() + ":" +
                message.lineNumber() + ")");
            return true;
        }
    }

    /** API 21+ file chooser: theme import and any other `<input type=file>`. */
    private final class ChromeClient21 extends ChromeClient {
        @Override
        public boolean onShowFileChooser(
            WebView view,
            ValueCallback<Uri[]> callback,
            FileChooserParams params
        ) {
            if (filePathCallback != null) {
                filePathCallback.onReceiveValue(null);
            }
            filePathCallback = callback;
            try {
                Intent intent = params.createIntent();
                startActivityForResult(
                    Intent.createChooser(intent, "Select file"),
                    FILE_CHOOSER_REQUEST
                );
                return true;
            } catch (Exception error) {
                filePathCallback = null;
                Log.w(TAG, "file chooser unavailable", error);
                return false;
            }
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        if (requestCode == FILE_CHOOSER_REQUEST) {
            if (filePathCallback == null) return;
            Uri[] result = null;
            if (resultCode == RESULT_OK && data != null) {
                ClipData clip = data.getClipData();
                if (clip != null && clip.getItemCount() > 0) {
                    result = new Uri[clip.getItemCount()];
                    for (int i = 0; i < clip.getItemCount(); i++) {
                        result[i] = clip.getItemAt(i).getUri();
                    }
                } else if (data.getData() != null) {
                    result = new Uri[] { data.getData() };
                }
            }
            filePathCallback.onReceiveValue(result);
            filePathCallback = null;
            return;
        }
        super.onActivityResult(requestCode, resultCode, data);
    }

    private void showFatal(String message) {
        if (fatalView == null) return;
        if (webView != null) webView.setVisibility(View.GONE);
        fatalView.setText(message);
        fatalView.setVisibility(View.VISIBLE);
    }

    @Override
    public void onBackPressed() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
            return;
        }
        super.onBackPressed();
    }

    @Override
    protected void onSaveInstanceState(Bundle outState) {
        if (webView != null) webView.saveState(outState);
        super.onSaveInstanceState(outState);
    }

    @Override
    protected void onDestroy() {
        nativeExecutor.shutdownNow();
        if (webView != null) {
            webView.removeJavascriptInterface("TaikyokuAndroid");
            webView.setWebChromeClient(null);
            webView.setWebViewClient(null);
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }
}
