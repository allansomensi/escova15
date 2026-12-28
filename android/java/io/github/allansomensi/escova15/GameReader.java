package io.github.allansomensi.escova15;

import android.content.Context;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.os.LocaleList;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.LocaleSpan;
import android.util.Log;
import android.view.MotionEvent;
import android.view.View;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityManager;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import android.view.accessibility.AccessibilityNodeProvider;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The game for TalkBack and the other accessibility services.
 *
 * The game draws one picture; while a service is on, it also sends a list of
 * what is in it (crates/game/src/a11y.rs), which this class shows the system
 * as if each thing were a view of its own. Everything here runs on the UI
 * thread, on the last list that came: the system is never left waiting for
 * the game.
 */
final class GameReader extends AccessibilityNodeProvider {
    /** Something the reader can stop at, as crates/game/src/a11y.rs writes it. */
    private static final class Node {
        int id, parent, state;
        char kind;
        /** In the surface's pixels. */
        final Rect box = new Rect();
        String label = "", value = "";

        boolean enabled() {
            return (state & 8) == 0;
        }

        boolean on() {
            return (state & 1) != 0;
        }

        boolean same(Node o) {
            return kind == o.kind && state == o.state && label.equals(o.label) && value.equals(o.value);
        }
    }

    /** What the reader asks of the game. */
    private static final int PRESS = 0, MORE = 1, LESS = 2;
    private static final int NONE = Integer.MIN_VALUE;

    private final View host;
    private final AccessibilityManager manager;
    private Map<Integer, Node> nodes = new LinkedHashMap<>();
    private LocaleList language = LocaleList.getEmptyLocaleList();
    private int focused = NONE;
    private int hovered = NONE;

    GameReader(View host) {
        this.host = host;
        manager = (AccessibilityManager) host.getContext().getSystemService(Context.ACCESSIBILITY_SERVICE);
        if (manager != null) {
            manager.addAccessibilityStateChangeListener(MainActivity::nativeReader);
            MainActivity.nativeReader(manager.isEnabled());
        }
    }

    private boolean active() {
        return manager != null && manager.isEnabled();
    }

    // ---------------------------------------------------------------
    // From the game.

    /** A new list: one thing a line, its fields separated by tabs. */
    void show(String list, String lang) {
        language = LocaleList.forLanguageTags(lang);
        Map<Integer, Node> fresh = new LinkedHashMap<>();
        for (String line : list.split("\n")) {
            String[] f = line.split("\t", -1);
            if (f.length < 10) {
                continue;
            }
            try {
                Node n = new Node();
                n.id = Integer.parseInt(f[0]);
                n.parent = Integer.parseInt(f[1]);
                n.kind = f[2].charAt(0);
                n.state = Integer.parseInt(f[3]);
                int x = Integer.parseInt(f[4]), y = Integer.parseInt(f[5]);
                n.box.set(x, y, x + Integer.parseInt(f[6]), y + Integer.parseInt(f[7]));
                n.label = f[8];
                n.value = f[9];
                fresh.put(n.id, n);
            } catch (RuntimeException e) {
                Log.w(MainActivity.TAG, "a11y line: " + e);
            }
        }
        Map<Integer, Node> old = nodes;
        nodes = fresh;
        if (!active()) {
            return;
        }
        if (focused != NONE && !fresh.containsKey(focused)) {
            focused = NONE;
        }
        if (!old.keySet().equals(fresh.keySet())) {
            changed(View.NO_ID, AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE);
        }
        Node now = fresh.get(focused), before = old.get(focused);
        if (now != null && before != null && !now.same(before)) {
            if (now.kind == 'e' && !now.on() && !now.value.equals(before.value)) {
                typed(now, before.value);
            } else {
                changed(focused, AccessibilityEvent.CONTENT_CHANGE_TYPE_TEXT
                    | AccessibilityEvent.CONTENT_CHANGE_TYPE_CONTENT_DESCRIPTION);
            }
        }
    }

    /** Something that is only seen (a card played, a notice), in words. */
    @SuppressWarnings("deprecation")
    void say(String text, String lang) {
        if (active()) {
            language = LocaleList.forLanguageTags(lang);
            // (Android 16 would rather have live regions, which speak a view's
            // own text when it changes; nothing drawn here holds these words)
            host.announceForAccessibility(spoken(text));
        }
    }

    /** `text`, to be read in the game's language, which may not be the phone's. */
    private CharSequence spoken(String text) {
        if (language.isEmpty()) {
            return text;
        }
        SpannableString s = new SpannableString(text);
        s.setSpan(new LocaleSpan(language), 0, s.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        return s;
    }

    // ---------------------------------------------------------------
    // To the system.

    @SuppressWarnings("deprecation")
    private AccessibilityEvent event(int type, int id) {
        AccessibilityEvent e = AccessibilityEvent.obtain(type);
        e.setPackageName(host.getContext().getPackageName());
        e.setSource(host, id);
        Node n = nodes.get(id);
        if (n != null) {
            e.setClassName(className(n));
            e.setEnabled(n.enabled());
            e.setPassword(n.kind == 'e' && n.on());
            e.setContentDescription(spoken(n.label));
        } else {
            e.setClassName(host.getClass().getName());
        }
        return e;
    }

    private void send(AccessibilityEvent e) {
        if (active() && host.getParent() != null) {
            host.getParent().requestSendAccessibilityEvent(host, e);
        }
    }

    private void changed(int id, int what) {
        AccessibilityEvent e = event(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED, id);
        e.setContentChangeTypes(what);
        send(e);
    }

    /** A field's text went from `before` to what it holds now. */
    private void typed(Node n, String before) {
        String now = n.value;
        int start = 0;
        while (start < Math.min(before.length(), now.length()) && before.charAt(start) == now.charAt(start)) {
            start++;
        }
        int end = 0;
        while (end < Math.min(before.length(), now.length()) - start
                && before.charAt(before.length() - 1 - end) == now.charAt(now.length() - 1 - end)) {
            end++;
        }
        AccessibilityEvent e = event(AccessibilityEvent.TYPE_VIEW_TEXT_CHANGED, n.id);
        e.setBeforeText(before);
        e.getText().add(now);
        e.setFromIndex(start);
        e.setRemovedCount(before.length() - start - end);
        e.setAddedCount(now.length() - start - end);
        send(e);
    }

    private static String className(Node n) {
        switch (n.kind) {
            case 't':
                return "android.widget.TextView";
            case 's':
                return "android.widget.Switch";
            case 'c':
                return "android.widget.RadioButton";
            case 'v':
                return "android.widget.SeekBar";
            case 'e':
                return "android.widget.EditText";
            case 'l':
                return "android.widget.ScrollView";
            default:
                return "android.widget.Button";
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public AccessibilityNodeInfo createAccessibilityNodeInfo(int id) {
        if (id == HOST_VIEW_ID) {
            AccessibilityNodeInfo info = AccessibilityNodeInfo.obtain(host);
            host.onInitializeAccessibilityNodeInfo(info);
            for (Node n : nodes.values()) {
                if (n.parent == 0) {
                    info.addChild(host, n.id);
                }
            }
            return info;
        }
        Node n = nodes.get(id);
        if (n == null) {
            return null;
        }
        AccessibilityNodeInfo info = AccessibilityNodeInfo.obtain(host, id);
        info.setPackageName(host.getContext().getPackageName());
        info.setClassName(className(n));
        Node parent = nodes.get(n.parent);
        if (parent != null) {
            info.setParent(host, parent.id);
        } else {
            info.setParent(host);
        }
        Rect box = new Rect(n.box);
        if (parent != null) {
            box.offset(-parent.box.left, -parent.box.top);
        }
        info.setBoundsInParent(box);
        int[] at = new int[2];
        host.getLocationOnScreen(at);
        box.set(n.box);
        box.offset(at[0], at[1]);
        info.setBoundsInScreen(box);
        info.setEnabled(n.enabled());
        info.setVisibleToUser(true);
        info.setImportantForAccessibility(true);
        boolean here = id == focused;
        info.setAccessibilityFocused(here);
        info.addAction(here ? AccessibilityAction.ACTION_CLEAR_ACCESSIBILITY_FOCUS
            : AccessibilityAction.ACTION_ACCESSIBILITY_FOCUS);

        if (n.kind == 'l') {
            info.setScrollable(true);
            if ((n.state & 2) != 0) {
                info.addAction(AccessibilityAction.ACTION_SCROLL_FORWARD);
            }
            if ((n.state & 1) != 0) {
                info.addAction(AccessibilityAction.ACTION_SCROLL_BACKWARD);
            }
            for (Node child : nodes.values()) {
                if (child.parent == id) {
                    info.addChild(host, child.id);
                }
            }
            return info;
        }
        if (n.kind == 't') {
            info.setText(spoken(n.label));
            return info;
        }
        if (n.kind == 'e') {
            info.setEditable(true);
            info.setPassword(n.on());
            info.setText(n.value);
            if (Build.VERSION.SDK_INT >= 26) {
                info.setHintText(spoken(n.label));
                info.setShowingHintText(false);
            }
        } else {
            info.setContentDescription(spoken(n.label));
        }
        if (n.kind == 's' || n.kind == 'c') {
            info.setCheckable(true);
            info.setChecked(n.on());
        }
        if (n.kind == 'v') {
            float value = 0;
            try {
                value = Integer.parseInt(n.value);
            } catch (NumberFormatException e) {
                // (left at 0)
            }
            info.setRangeInfo(AccessibilityNodeInfo.RangeInfo.obtain(
                AccessibilityNodeInfo.RangeInfo.RANGE_TYPE_PERCENT, 0, 100, value));
            info.addAction(AccessibilityAction.ACTION_SCROLL_FORWARD);
            info.addAction(AccessibilityAction.ACTION_SCROLL_BACKWARD);
        }
        info.setFocusable(true);
        info.setClickable(n.enabled());
        if (n.enabled()) {
            info.addAction(AccessibilityAction.ACTION_CLICK);
        }
        return info;
    }

    @Override
    public List<AccessibilityNodeInfo> findAccessibilityNodeInfosByText(String text, int id) {
        List<AccessibilityNodeInfo> found = new ArrayList<>();
        String wanted = text.toLowerCase(Locale.ROOT);
        for (Node n : new ArrayList<>(nodes.values())) {
            if ((id == HOST_VIEW_ID || n.id == id || n.parent == id)
                    && n.label.toLowerCase(Locale.ROOT).contains(wanted)) {
                found.add(createAccessibilityNodeInfo(n.id));
            }
        }
        return found;
    }

    @Override
    public AccessibilityNodeInfo findFocus(int kind) {
        return kind == AccessibilityNodeInfo.FOCUS_ACCESSIBILITY && focused != NONE
            ? createAccessibilityNodeInfo(focused) : null;
    }

    @Override
    public boolean performAction(int id, int action, Bundle args) {
        if (id == HOST_VIEW_ID) {
            return host.performAccessibilityAction(action, args);
        }
        Node n = nodes.get(id);
        if (n == null) {
            return false;
        }
        switch (action) {
            case AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS: {
                if (focused == id) {
                    return false;
                }
                int before = focused;
                focused = id;
                if (before != NONE) {
                    send(event(AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUS_CLEARED, before));
                }
                send(event(AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUSED, id));
                return true;
            }
            case AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS:
                if (focused != id) {
                    return false;
                }
                focused = NONE;
                send(event(AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUS_CLEARED, id));
                return true;
            case AccessibilityNodeInfo.ACTION_CLICK:
                if (n.kind == 't' || n.kind == 'l' || !n.enabled()) {
                    return false;
                }
                MainActivity.nativeReaderAsks(id, PRESS);
                send(event(AccessibilityEvent.TYPE_VIEW_CLICKED, id));
                return true;
            case AccessibilityNodeInfo.ACTION_SCROLL_FORWARD:
            case AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD: {
                boolean more = action == AccessibilityNodeInfo.ACTION_SCROLL_FORWARD;
                if (n.kind != 'v' && !(n.kind == 'l' && (n.state & (more ? 2 : 1)) != 0)) {
                    return false;
                }
                MainActivity.nativeReaderAsks(id, more ? MORE : LESS);
                if (n.kind == 'l') {
                    send(event(AccessibilityEvent.TYPE_VIEW_SCROLLED, id));
                }
                return true;
            }
            default:
                return false;
        }
    }

    /** A finger exploring the screen: the reader hears what is under it. */
    boolean hover(MotionEvent event) {
        if (manager == null || !manager.isTouchExplorationEnabled()) {
            return false;
        }
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_HOVER_ENTER:
            case MotionEvent.ACTION_HOVER_MOVE: {
                Node n = under((int) event.getX(), (int) event.getY());
                hoverOn(n == null ? NONE : n.id);
                return n != null;
            }
            case MotionEvent.ACTION_HOVER_EXIT:
                hoverOn(NONE);
                return true;
            default:
                return false;
        }
    }

    private void hoverOn(int id) {
        if (id == hovered) {
            return;
        }
        int before = hovered;
        hovered = id;
        if (id != NONE) {
            send(event(AccessibilityEvent.TYPE_VIEW_HOVER_ENTER, id));
        }
        if (before != NONE) {
            send(event(AccessibilityEvent.TYPE_VIEW_HOVER_EXIT, before));
        }
    }

    /** The smallest thing at a point (a button in a tile, before the tile);
     * of two as large, the one drawn last, which is on top (cards in a hand). */
    private Node under(int x, int y) {
        Node best = null;
        long size = Long.MAX_VALUE;
        for (Node n : nodes.values()) {
            long s = (long) n.box.width() * n.box.height();
            if (n.box.contains(x, y) && s <= size) {
                best = n;
                size = s;
            }
        }
        return best;
    }
}
