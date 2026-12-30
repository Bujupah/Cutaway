package com.cutaway.game;

import android.app.AlertDialog;
import android.app.NativeActivity;
import android.os.Bundle;
import android.text.InputFilter;
import android.text.InputType;
import android.view.DisplayCutout;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.Button;
import android.widget.LinearLayout;
import android.view.Gravity;

public final class CutawayActivity extends NativeActivity {
    static { System.loadLibrary("cutaway_android"); }
    private static native void finishEdit(long id, String text);
    private static native void setInsets(int left, int top, int right, int bottom);
    private AlertDialog editor;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        WindowManager.LayoutParams layout = getWindow().getAttributes();
        layout.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        getWindow().setAttributes(layout);
        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            DisplayCutout cutout = insets.getDisplayCutout();
            if (cutout == null) setInsets(0, 0, 0, 0);
            else setInsets(cutout.getSafeInsetLeft(), cutout.getSafeInsetTop(),
                           cutout.getSafeInsetRight(), cutout.getSafeInsetBottom());
            return view.onApplyWindowInsets(insets);
        });
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN |
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_FULLSCREEN |
                View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
    }

    // Called by Bevy on a game thread. Back or Cancel preserves the draft.
    public void edit(long id, String title, String value, int max) {
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed() || editor != null) return;
            EditText field = new EditText(this);
            field.setSingleLine();
            field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
            field.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
            field.setFilters(new InputFilter[]{new InputFilter.LengthFilter(max)});
            field.setText(value);
            field.setSelection(field.length());
            field.setHint(title);
            field.setContentDescription(title);
            // A stacked dialog loses its input row on short landscape screens.
            LinearLayout row = new LinearLayout(this);
            row.setGravity(Gravity.CENTER_VERTICAL);
            int pad = Math.round(8 * getResources().getDisplayMetrics().density);
            row.setPadding(pad, 0, pad, 0);
            row.addView(field, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1));
            Button cancel = new Button(this);
            cancel.setText(android.R.string.cancel);
            Button ok = new Button(this);
            ok.setText(android.R.string.ok);
            row.addView(cancel);
            row.addView(ok);
            AlertDialog dialog = new AlertDialog.Builder(this)
                .setView(row)
                .setOnCancelListener(d -> finishEdit(id, null))
                .setOnDismissListener(d -> editor = null)
                .create();
            editor = dialog;
            cancel.setOnClickListener(v -> dialog.cancel());
            ok.setOnClickListener(v -> {
                finishEdit(id, field.getText().toString());
                dialog.dismiss();
            });
            field.setOnEditorActionListener((view, action, event) -> {
                if (action != EditorInfo.IME_ACTION_DONE) return false;
                ok.performClick();
                return true;
            });
            field.requestFocus();
            dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
            dialog.show();
        });
    }
}
