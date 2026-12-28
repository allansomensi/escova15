package io.github.allansomensi.escova15;

import android.Manifest;
import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.os.LocaleList;
import android.provider.Settings;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Log;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.window.OnBackInvokedDispatcher;

import quad_native.QuadNative;

/**
 * The game's one activity. The game itself is native (libescova15.so,
 * crates/android): miniquad's QuadNative starts it and hands it the
 * surface, the fingers and the keys. The methods below are called by name
 * from Rust (vendor/miniquad/src/native/android.rs and
 * crates/game/src/android.rs): keep their names and signatures.
 */
public final class MainActivity extends Activity {
    static final String TAG = "Escova15";

    static {
        System.loadLibrary("escova15");
    }

    /** The on-screen keyboard came up (covering `height` pixels of the game's
     *  surface, from its bottom) or went away (crates/android). */
    static native void nativeKeyboardShown(boolean shown, int height);

    /** The game is on the screen, or went to the background (crates/android). */
    static native void nativeForeground(boolean foreground);

    /** A screen reader (or another accessibility service) was turned on or off
     *  (crates/android). */
    static native void nativeReader(boolean on);

    /** The reader's user pressed (0) the thing `id`, or moved it on (1) or
     *  back (2) (crates/android). */
    static native void nativeReaderAsks(int id, int what);

    private static final String NOTIFICATION_CHANNEL = "game";
    private static final int NOTIFICATION_ID = 1;
    private static final String PREFS = "app";
    private static final String ASKED_NOTIFICATIONS = "asked_notifications";

    private GameSurface surface;
    private boolean fullscreen;
    private boolean keyboardShown;
    private int keyboardHeight;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // Where the game keeps its progress and settings (the app's own
        // folder, kept until the app is uninstalled), and the language the
        // phone (or this app, Android 13 and later) is set to.
        setEnv("ESCOVA_DATA_DIR", getFilesDir().getAbsolutePath());
        LocaleList locales = getResources().getConfiguration().getLocales();
        if (!locales.isEmpty()) {
            setEnv("ESCOVA_LOCALE", locales.get(0).toLanguageTag());
        }
        // The screen's density, as Android sizes its own apps by it (it
        // follows the player's "display size" setting too): the game makes
        // its text and buttons as large in millimetres as theirs.
        setEnv("ESCOVA_DPI", Integer.toString(getResources().getDisplayMetrics().densityDpi));
        // How large the player likes text, and whether they turned animations
        // off: what a new game starts with.
        setEnv("ESCOVA_FONT_SCALE", Float.toString(getResources().getConfiguration().fontScale));
        if (Settings.Global.getFloat(getContentResolver(), Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f) {
            setEnv("ESCOVA_REDUCE_MOTION", "1");
        }
        // A match runs for a while without a touch (the rivals' turns).
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        // Drawn under a camera cutout too; SafeAreaLayout keeps the game
        // clear of it. From Android 11, "always" (Android 15 deprecates the
        // short edges' mode, and treats it as this one anyway).
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().getAttributes().layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        } else if (Build.VERSION.SDK_INT >= 28) {
            setCutoutShortEdges();
        }
        surface = new GameSurface(this);
        SafeAreaLayout layout = new SafeAreaLayout(this);
        layout.addView(surface, new ViewGroup.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        setContentView(layout);
        if (Build.VERSION.SDK_INT >= 33) {
            // Back (the gesture or the button) goes to the game, which steps
            // back a screen; on the main menu it calls moveToBack.
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::back);
        }
        QuadNative.activityOnCreate(this);
    }

    private static void setEnv(String name, String value) {
        try {
            Os.setenv(name, value, true);
        } catch (ErrnoException e) {
            Log.w(TAG, "setenv " + name + ": " + e);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        QuadNative.activityOnResume();
        if (fullscreen) {
            hideSystemBars();
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        QuadNative.activityOnPause();
    }

    // The game counts as on screen while it can be seen: a dialog over it (the
    // notification permission) or split screen pauses it without hiding it.
    @Override
    protected void onStart() {
        super.onStart();
        nativeForeground(true);
        // back in the game: a "match found" waiting in the shade is old news
        try {
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm != null) {
                nm.cancel(NOTIFICATION_ID);
            }
        } catch (Exception e) {
            Log.w(TAG, "cancel notification: " + e);
        }
    }

    @Override
    protected void onStop() {
        nativeForeground(false);
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        QuadNative.activityOnDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        // A dialog or the notification shade may have shown the bars.
        if (hasFocus && fullscreen) {
            hideSystemBars();
        }
    }

    /** Back before Android 13 (later, the callback registered in onCreate). */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        back();
    }

    private void back() {
        QuadNative.surfaceOnKeyDown(KeyEvent.KEYCODE_BACK);
        QuadNative.surfaceOnKeyUp(KeyEvent.KEYCODE_BACK);
    }

    /** SafeAreaLayout: the keyboard's state, told to the game when it changes. */
    void keyboardShown(boolean shown, int height) {
        if (shown != keyboardShown || height != keyboardHeight) {
            keyboardShown = shown;
            keyboardHeight = height;
            nativeKeyboardShown(shown, height);
        }
    }

    /** Android 9 and 10: under a cutout on the short edges (the long side
     * held sideways has none). */
    @SuppressWarnings("deprecation")
    private void setCutoutShortEdges() {
        getWindow().getAttributes().layoutInDisplayCutoutMode =
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
    }

    @SuppressWarnings("deprecation")
    private void hideSystemBars() {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController c = decor.getWindowInsetsController();
            if (c != null) {
                c.hide(WindowInsets.Type.systemBars());
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    @SuppressWarnings("deprecation")
    private void showSystemBars() {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = decor.getWindowInsetsController();
            if (c != null) {
                c.show(WindowInsets.Type.systemBars());
            }
        } else {
            decor.setSystemUiVisibility(0);
        }
    }

    // ---------------------------------------------------------------
    // Called by miniquad (vendor/miniquad/src/native/android.rs).

    public void setFullScreen(final boolean on) {
        runOnUiThread(() -> {
            fullscreen = on;
            if (on) {
                hideSystemBars();
            } else {
                showSystemBars();
            }
        });
    }

    public void showKeyboard(final boolean show) {
        runOnUiThread(() -> {
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm == null) {
                return;
            }
            if (show) {
                surface.requestFocus();
                // A new field: the keyboard forgets what it was composing.
                imm.restartInput(surface);
                imm.showSoftInput(surface, 0);
            } else {
                imm.hideSoftInputFromWindow(surface.getWindowToken(), 0);
            }
        });
    }

    public String getClipboardText() {
        ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (clipboard == null || !clipboard.hasPrimaryClip()) {
            return null;
        }
        ClipData clip = clipboard.getPrimaryClip();
        if (clip == null || clip.getItemCount() < 1) {
            return null;
        }
        CharSequence text = clip.getItemAt(0).coerceToText(this);
        return text == null ? null : text.toString();
    }

    public void setClipboardText(String text) {
        ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (clipboard != null) {
            clipboard.setPrimaryClip(ClipData.newPlainText("Escova 15", text));
        }
    }

    // ---------------------------------------------------------------
    // Called by the game (crates/game/src/android.rs). Each catches its
    // own exceptions: one left pending would end the process.

    public void openUrl(final String url) {
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
            } catch (Exception e) {
                Log.w(TAG, "openUrl: " + e);
            }
        });
    }

    public void openStorePage() {
        runOnUiThread(() -> {
            String id = getPackageName();
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=" + id)));
            } catch (ActivityNotFoundException e) {
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW,
                        Uri.parse("https://play.google.com/store/apps/details?id=" + id)));
                } catch (Exception e2) {
                    Log.w(TAG, "openStorePage: " + e2);
                }
            } catch (Exception e) {
                Log.w(TAG, "openStorePage: " + e);
            }
        });
    }

    public void moveToBack() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    /** The menu's Quit: the activity ends and leaves the recent apps; its
     * end ends the game's loop and the process (vendor/miniquad). */
    public void quit() {
        runOnUiThread(this::finishAndRemoveTask);
    }

    public void askNotificationPermission() {
        if (Build.VERSION.SDK_INT < 33) {
            return;
        }
        runOnUiThread(() -> {
            try {
                if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        == PackageManager.PERMISSION_GRANTED) {
                    return;
                }
                SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
                if (prefs.getBoolean(ASKED_NOTIFICATIONS, false)) {
                    return;
                }
                prefs.edit().putBoolean(ASKED_NOTIFICATIONS, true).apply();
                requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
            } catch (Exception e) {
                Log.w(TAG, "askNotificationPermission: " + e);
            }
        });
    }

    private WifiManager.MulticastLock lanLock;

    /** "1" while this phone hosts a table on the local network: the Wi-Fi
     * keeps the broadcast queries of the games looking for tables (many
     * phones drop them to save battery). "0" lets them go again. */
    public void lanLock(String on) {
        try {
            if ("1".equals(on)) {
                if (lanLock == null) {
                    WifiManager wifi = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
                    if (wifi == null) {
                        return;
                    }
                    lanLock = wifi.createMulticastLock("escova15-lan");
                    lanLock.setReferenceCounted(false);
                }
                lanLock.acquire();
            } else if (lanLock != null && lanLock.isHeld()) {
                lanLock.release();
            }
        } catch (Exception e) {
            Log.w(TAG, "lanLock: " + e);
        }
    }

    /** "1" keeps the screen on (a match runs a while without a touch: the
     * rivals' turns), "0" lets it go dark as usual (the player left the
     * phone on a menu). */
    public void keepScreenOn(final String on) {
        runOnUiThread(() -> {
            if ("1".equals(on)) {
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            } else {
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            }
        });
    }

    /** A light tap under the finger (a button pressed), when the player
     * keeps the system's touch feedback on. */
    public void haptic() {
        runOnUiThread(() -> {
            try {
                surface.performHapticFeedback(Build.VERSION.SDK_INT >= 27
                    ? HapticFeedbackConstants.KEYBOARD_PRESS
                    : HapticFeedbackConstants.VIRTUAL_KEY);
            } catch (Exception e) {
                Log.w(TAG, "haptic: " + e);
            }
        });
    }

    /** What a screen reader finds in the picture, in the language `lang`. */
    public void a11yNodes(final String list, final String lang) {
        runOnUiThread(() -> {
            try {
                surface.reader.show(list, lang);
            } catch (Exception e) {
                Log.w(TAG, "a11yNodes: " + e);
            }
        });
    }

    /** Speaks `text`, in the language `lang`, through the screen reader. */
    public void a11ySay(final String text, final String lang) {
        runOnUiThread(() -> {
            try {
                surface.reader.say(text, lang);
            } catch (Exception e) {
                Log.w(TAG, "a11ySay: " + e);
            }
        });
    }

    public void notify(String title, String text) {
        try {
            if (Build.VERSION.SDK_INT >= 33
                    && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED) {
                return;
            }
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm == null) {
                return;
            }
            if (nm.getNotificationChannel(NOTIFICATION_CHANNEL) == null) {
                // Named after the game in the system's settings.
                CharSequence name = getApplicationInfo().loadLabel(getPackageManager());
                nm.createNotificationChannel(new NotificationChannel(
                    NOTIFICATION_CHANNEL, name, NotificationManager.IMPORTANCE_HIGH));
            }
            Intent open = new Intent(this, MainActivity.class)
                .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            PendingIntent tap = PendingIntent.getActivity(this, 0, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            // The resources keep the Java package's name (tools/android.py renames only the
            // app's identity), so they are looked up under the package of a known one.
            int launcher = getApplicationInfo().icon;
            int icon = getResources().getIdentifier("ic_notification", "drawable",
                getResources().getResourcePackageName(launcher));
            Notification n = new Notification.Builder(this, NOTIFICATION_CHANNEL)
                .setSmallIcon(icon != 0 ? icon : launcher)
                .setContentTitle(title)
                .setContentText(text)
                .setStyle(new Notification.BigTextStyle().bigText(text))
                .setColor(0xFFC9A55A)
                .setCategory(Notification.CATEGORY_MESSAGE)
                .setContentIntent(tap)
                .setAutoCancel(true)
                .build();
            nm.notify(NOTIFICATION_ID, n);
        } catch (Exception e) {
            Log.w(TAG, "notify: " + e);
        }
    }
}
