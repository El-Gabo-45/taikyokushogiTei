package com.elgabo45.taikyokushogi;

import org.json.JSONArray;
import org.json.JSONObject;

/** One legal destination returned by `GET /api/moves`, including ambiguity data. */
final class MoveChoice {
    final int toRow;
    final int toCol;
    final boolean promotion;
    final int midSq;
    final String captured;
    final boolean igui;

    MoveChoice(
        int toRow,
        int toCol,
        boolean promotion,
        int midSq,
        String captured,
        boolean igui
    ) {
        this.toRow = toRow;
        this.toCol = toCol;
        this.promotion = promotion;
        this.midSq = midSq;
        this.captured = captured;
        this.igui = igui;
    }

    /** Parse one entry of the `moves` array from `/api/moves`. */
    static MoveChoice fromJson(JSONObject value) {
        JSONArray to = value.optJSONArray("to");
        int row = to == null ? -1 : to.optInt(0, -1);
        int col = to == null ? -1 : to.optInt(1, -1);
        int mid = value.has("mid_sq") && !value.isNull("mid_sq")
            ? value.optInt("mid_sq", -1)
            : -1;
        String captured = value.has("captured") && !value.isNull("captured")
            ? value.optString("captured", null)
            : null;
        return new MoveChoice(
            row,
            col,
            value.optBoolean("promotion", false),
            mid,
            captured,
            value.optBoolean("is_igui", false)
        );
    }

    /** Human-readable label for the ambiguity dialog. */
    String describe() {
        StringBuilder out = new StringBuilder();
        out.append("Move to (").append(toRow).append(", ").append(toCol).append(')');
        if (promotion) out.append(" · promote");
        if (igui) out.append(" · igui (capture in place)");
        if (captured != null) out.append(" · captures ").append(captured);
        if (midSq >= 0) {
            out.append(" · bystander ")
                .append(midSq / 36)
                .append(", ")
                .append(midSq % 36);
        }
        return out.toString();
    }
}
