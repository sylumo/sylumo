package dev.sylumo;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;

public class SylumoActivity extends NativeActivity {
    private static boolean nativeLoaded;

    private EditText ime;
    private int insetTop, insetBottom, insetLeft, insetRight, imeBottom;
    private String clipboardCache = "";

    private static native void nativeCommitText(String text);
    private static native void nativePreedit(String text);
    private static native void nativeFilePicked(String path);
    private static native void nativeInsetsChanged();
    private static native void nativeBack();
    static native void nativeA11yActivate(float x, float y);
    private boolean imeSilent;
    private SylumoA11y a11y;

    private static synchronized void loadAppLibrary(SylumoActivity activity) {
        if (nativeLoaded) {
            return;
        }
        String lib = "sylumo";
        try {
            ActivityInfo info = activity.getPackageManager().getActivityInfo(
                activity.getComponentName(),
                PackageManager.GET_META_DATA
            );
            if (info.metaData != null) {
                String named = info.metaData.getString("android.app.lib_name");
                if (named != null && named.length() > 0) {
                    lib = named;
                }
            }
        } catch (Exception ignored) {
        }
        System.loadLibrary(lib);
        nativeLoaded = true;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        loadAppLibrary(this);
        super.onCreate(savedInstanceState);
        final View decor = getWindow().getDecorView();
        decor.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                Insets imeInsets = insets.getInsets(WindowInsets.Type.ime());
                insetTop = bars.top;
                insetBottom = bars.bottom;
                insetLeft = bars.left;
                insetRight = bars.right;
                imeBottom = imeInsets.bottom;
                nativeInsetsChanged();
                return v.onApplyWindowInsets(insets);
            }
        });
        decor.setContentDescription("Sylumo");
        a11y = new SylumoA11y(decor);
        View.AccessibilityDelegate delegate = new View.AccessibilityDelegate() {
            @Override
            public AccessibilityNodeProvider getAccessibilityNodeProvider(View host) {
                return a11y;
            }
        };
        decor.setAccessibilityDelegate(delegate);
        decor.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
        View content = findViewById(android.R.id.content);
        if (content != null) {
            content.setAccessibilityDelegate(delegate);
            content.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
        }
    }

    public String sylumoFilesDir() {
        return getFilesDir().getAbsolutePath();
    }

    public void sylumoSetA11yLabel(String label) {
        final String text = label == null ? "Sylumo" : label;
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                View decor = getWindow().getDecorView();
                decor.setContentDescription(text);
                if (a11y != null) {
                    a11y.reload(new File(getFilesDir(), "sylumo-a11y.json"));
                    decor.sendAccessibilityEvent(android.view.accessibility.AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED);
                }
            }
        });
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK && event.getAction() == KeyEvent.ACTION_DOWN) {
            nativeBack();
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @Override
    public void onBackPressed() {
        nativeBack();
    }

    public void sylumoShowKeyboard() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (ime == null) {
                    ime = new EditText(SylumoActivity.this) {
                        @Override
                        public boolean onKeyPreIme(int keyCode, KeyEvent event) {
                            if (keyCode == KeyEvent.KEYCODE_BACK && event.getAction() == KeyEvent.ACTION_DOWN) {
                                nativeBack();
                                return true;
                            }
                            return super.onKeyPreIme(keyCode, event);
                        }
                    };
                    ime.setAlpha(0.01f);
                    ime.setFocusable(true);
                    ime.setFocusableInTouchMode(true);
                    addContentView(ime, new FrameLayout.LayoutParams(120, 48));
                    ime.addTextChangedListener(new TextWatcher() {
                        public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
                        public void onTextChanged(CharSequence s, int start, int before, int count) {}
                        public void afterTextChanged(Editable s) {
                            if (imeSilent) {
                                return;
                            }
                            int start = BaseInputConnection.getComposingSpanStart(s);
                            int end = BaseInputConnection.getComposingSpanEnd(s);
                            if (start >= 0 && end > start) {
                                nativePreedit(s.subSequence(start, end).toString());
                                return;
                            }
                            nativePreedit("");
                            if (s.length() > 0) {
                                nativeCommitText(s.toString());
                                imeSilent = true;
                                s.clear();
                                imeSilent = false;
                            }
                        }
                    });
                }
                ime.requestFocus();
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (imm != null) {
                    boolean shown = imm.showSoftInput(ime, InputMethodManager.SHOW_FORCED);
                    if (!shown) {
                        imm.toggleSoftInput(InputMethodManager.SHOW_FORCED, 0);
                    }
                }
            }
        });
    }

    public void sylumoHideKeyboard() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                View focus = getCurrentFocus();
                if (imm != null && focus != null) {
                    imm.hideSoftInputFromWindow(focus.getWindowToken(), 0);
                }
            }
        });
    }

    public String sylumoClipboardGet() {
        ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (cm != null && cm.hasPrimaryClip()) {
            ClipData clip = cm.getPrimaryClip();
            if (clip != null && clip.getItemCount() > 0 && clip.getItemAt(0).getText() != null) {
                return clip.getItemAt(0).getText().toString();
            }
        }
        return clipboardCache;
    }

    public void sylumoClipboardSet(String text) {
        clipboardCache = text == null ? "" : text;
        ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (cm != null) {
            cm.setPrimaryClip(ClipData.newPlainText("sylumo", clipboardCache));
        }
    }

    public boolean sylumoPrefersDark() {
        int night = getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return night == Configuration.UI_MODE_NIGHT_YES;
    }

    public int sylumoInsetTop() { return insetTop; }
    public int sylumoInsetBottom() { return insetBottom; }
    public int sylumoInsetLeft() { return insetLeft; }
    public int sylumoInsetRight() { return insetRight; }
    public int sylumoImeBottom() { return imeBottom; }

    public void sylumoOpenUrl(String url) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
        } catch (Exception ignored) {
        }
    }

    public void sylumoOpenFolder() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        startActivityForResult(intent, 73);
    }

    public void sylumoOpenFile() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        startActivityForResult(intent, 71);
    }

    public void sylumoSaveFile(String suggested) {
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.putExtra(Intent.EXTRA_TITLE, suggested == null ? "untitled" : suggested);
        startActivityForResult(intent, 72);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            nativeFilePicked("");
            return;
        }
        if (requestCode == 73) {
            Uri uri = data.getData();
            try {
                getContentResolver().takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                );
            } catch (Exception ignored) {
            }
            nativeFilePicked(uri.toString());
            return;
        }
        nativeFilePicked(copyUri(data.getData()));
    }

    private String copyUri(Uri uri) {
        File out = new File(getCacheDir(), "sylumo-picked");
        try (InputStream in = getContentResolver().openInputStream(uri);
             FileOutputStream fos = new FileOutputStream(out)) {
            if (in == null) {
                return uri.toString();
            }
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) {
                fos.write(buf, 0, n);
            }
            return out.getAbsolutePath();
        } catch (Exception e) {
            return uri.toString();
        }
    }
}
