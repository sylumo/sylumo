package dev.sylumo;

import android.graphics.Rect;
import android.os.Bundle;
import android.view.View;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeProvider;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.util.ArrayList;
import org.json.JSONArray;
import org.json.JSONObject;

/** TalkBack bridge that exposes every JSON accessibility node as a virtual child. */
final class SylumoA11y extends AccessibilityNodeProvider {
    private final View host;
    private final ArrayList<Node> nodes = new ArrayList<Node>();

    SylumoA11y(View host) {
        this.host = host;
    }

    void reload(File dump) {
        nodes.clear();
        if (dump == null || !dump.isFile()) {
            return;
        }
        try {
            StringBuilder raw = new StringBuilder();
            BufferedReader reader = new BufferedReader(new FileReader(dump));
            String line;
            while ((line = reader.readLine()) != null) {
                raw.append(line);
            }
            reader.close();
            JSONObject root = new JSONObject(raw.toString());
            JSONArray arr = root.optJSONArray("nodes");
            if (arr == null) {
                return;
            }
            float density = host.getResources().getDisplayMetrics().density;
            int[] loc = new int[2];
            host.getLocationOnScreen(loc);
            for (int i = 0; i < arr.length(); i++) {
                JSONObject obj = arr.getJSONObject(i);
                JSONArray bounds = obj.optJSONArray("bounds");
                if (bounds == null || bounds.length() < 4) {
                    continue;
                }
                Node node = new Node();
                node.id = obj.optLong("id", i + 1);
                node.role = obj.optString("role", "Generic");
                node.label = obj.optString("label", "");
                node.value = obj.optString("value", "");
                node.focused = obj.optBoolean("focused", false);
                node.disabled = obj.optBoolean("disabled", false);
                int left = loc[0] + Math.round((float) bounds.getDouble(0) * density);
                int top = loc[1] + Math.round((float) bounds.getDouble(1) * density);
                int width = Math.max(1, Math.round((float) bounds.getDouble(2) * density));
                int height = Math.max(1, Math.round((float) bounds.getDouble(3) * density));
                node.screen = new Rect(left, top, left + width, top + height);
                node.parentBounds = new Rect(
                    Math.round((float) bounds.getDouble(0) * density),
                    Math.round((float) bounds.getDouble(1) * density),
                    Math.round((float) bounds.getDouble(0) * density) + width,
                    Math.round((float) bounds.getDouble(1) * density) + height
                );
                nodes.add(node);
            }
        } catch (Exception ignored) {
        }
    }

    @Override
    public AccessibilityNodeInfo createAccessibilityNodeInfo(int virtualViewId) {
        if (virtualViewId == View.NO_ID) {
            AccessibilityNodeInfo info = AccessibilityNodeInfo.obtain(host);
            host.onInitializeAccessibilityNodeInfo(info);
            for (int i = 0; i < nodes.size(); i++) {
                info.addChild(host, i + 1);
            }
            return info;
        }
        int index = virtualViewId - 1;
        if (index < 0 || index >= nodes.size()) {
            return null;
        }
        Node node = nodes.get(index);
        AccessibilityNodeInfo info = AccessibilityNodeInfo.obtain(host, virtualViewId);
        info.setPackageName(host.getContext().getPackageName());
        info.setClassName(className(node.role));
        info.setText(node.label);
        info.setContentDescription(node.label);
        if (node.value != null && node.value.length() > 0) {
            info.setText(node.value);
        }
        info.setEnabled(!node.disabled);
        info.setFocusable(true);
        info.setFocused(node.focused);
        info.setClickable(isClickable(node.role));
        info.setVisibleToUser(true);
        info.setBoundsInParent(node.parentBounds);
        info.setBoundsInScreen(node.screen);
        info.addAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS);
        if (isClickable(node.role)) {
            info.addAction(AccessibilityNodeInfo.ACTION_CLICK);
        }
        info.setParent(host);
        return info;
    }

    @Override
    public boolean performAction(int virtualViewId, int action, Bundle arguments) {
        int index = virtualViewId - 1;
        if (index < 0 || index >= nodes.size()) {
            return false;
        }
        if (action == AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS) {
            return true;
        }
        if (action == AccessibilityNodeInfo.ACTION_CLICK) {
            Node node = nodes.get(index);
            float density = host.getResources().getDisplayMetrics().density;
            float x = (node.parentBounds.centerX()) / density;
            float y = (node.parentBounds.centerY()) / density;
            SylumoActivity.nativeA11yActivate(x, y);
            return true;
        }
        return false;
    }

    private static boolean isClickable(String role) {
        return "Button".equals(role)
            || "Checkbox".equals(role)
            || "Radio".equals(role)
            || "Switch".equals(role)
            || "Tab".equals(role)
            || "Link".equals(role)
            || "MenuItem".equals(role)
            || "Navigation".equals(role);
    }

    private static String className(String role) {
        if ("Button".equals(role)) {
            return "android.widget.Button";
        }
        if ("Checkbox".equals(role) || "Switch".equals(role)) {
            return "android.widget.CheckBox";
        }
        if ("TextField".equals(role)) {
            return "android.widget.EditText";
        }
        if ("Image".equals(role)) {
            return "android.widget.ImageView";
        }
        return "android.view.View";
    }

    private static final class Node {
        long id;
        String role;
        String label;
        String value;
        boolean focused;
        boolean disabled;
        Rect screen;
        Rect parentBounds;
    }
}
