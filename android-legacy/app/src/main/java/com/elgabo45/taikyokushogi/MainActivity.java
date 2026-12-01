package com.elgabo45.taikyokushogi;

import android.app.Activity;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.widget.Button;
import android.widget.TextView;

import com.elgabo45.taikyokushogi.native.NativeBridge;

import org.json.JSONObject;

import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class MainActivity extends Activity {
    private final ExecutorService executor = Executors.newSingleThreadExecutor();
    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private TextView engineStatus;
    private TextView output;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setContentView(R.layout.activity_main);

        engineStatus = (TextView) findViewById(R.id.engineStatus);
        output = (TextView) findViewById(R.id.output);
        Button newGame = (Button) findViewById(R.id.newGame);
        Button undo = (Button) findViewById(R.id.undo);
        Button aiMove = (Button) findViewById(R.id.aiMove);

        newGame.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                runRequest("POST", "/api/new-game", "{}");
            }
        });
        undo.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                runRequest("POST", "/api/undo", "{}");
            }
        });
        aiMove.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                runRequest("POST", "/api/ai-move", "{}");
            }
        });

        executor.execute(new Runnable() {
            @Override public void run() {
                final boolean ready = NativeBridge.initialize();
                mainHandler.post(new Runnable() {
                    @Override public void run() {
                        if (ready) {
                            engineStatus.setText(
                                "Motor Rust activo - Android " +
                                Build.VERSION.RELEASE +
                                " - " + Build.CPU_ABI
                            );
                            runRequest("GET", "/api/engine-info", "");
                        } else {
                            engineStatus.setText("Motor Rust: error al inicializar");
                        }
                    }
                });
            }
        });
    }

    private void runRequest(final String method, final String path, final String body) {
        output.setText("Consultando " + method + " " + path + "...");
        executor.execute(new Runnable() {
            @Override public void run() {
                final String result = NativeBridge.request(method, path, body);
                mainHandler.post(new Runnable() {
                    @Override public void run() {
                        try {
                            JSONObject json = new JSONObject(result);
                            JSONObject pretty = json.optJSONObject("body");
                            output.setText(pretty == null
                                ? json.toString(2)
                                : pretty.toString(2));
                        } catch (Exception error) {
                            output.setText(result);
                        }
                    }
                });
            }
        });
    }

    @Override
    protected void onDestroy() {
        executor.shutdownNow();
        super.onDestroy();
    }
}
