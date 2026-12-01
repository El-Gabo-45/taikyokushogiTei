package com.elgabo45.taikyokushogi.native;

public final class NativeBridge {
    static {
        System.loadLibrary("taikyokushogi");
    }

    private NativeBridge() {
    }

    public static native boolean initialize();

    public static native String nativeRequest(
        String method,
        String path,
        String body
    );

    public static String request(String method, String path) {
        return request(method, path, "");
    }

    public static String request(String method, String path, String body) {
        return nativeRequest(method, path, body == null ? "" : body);
    }
}
