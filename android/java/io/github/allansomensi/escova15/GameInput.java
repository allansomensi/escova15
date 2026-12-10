package io.github.allansomensi.escova15;

import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;

import quad_native.QuadNative;

/**
 * What the on-screen keyboard types, as characters for the game's focused
 * field. A word being composed (Chinese, Japanese, Korean, a keyboard that
 * composes anyway) is typed as it goes and corrected with backspaces
 * (U+0018) when the keyboard changes it; the game's fields take U+0008 as
 * Backspace, U+007F as Delete and U+0018 as "take back a composed
 * character", which skips the ones the field had refused (crates/game/src/ui).
 */
final class GameInput extends BaseInputConnection {
    private static final int BACKSPACE = 0x08;
    private static final int DELETE = 0x7f;
    /** Takes back one character of the composing text (the game knows which it refused). */
    private static final int UNCOMPOSE = 0x18;

    /** The composing text already typed into the field. */
    private String composing = "";

    GameInput(View view) {
        super(view, false);
    }

    @Override
    public boolean commitText(CharSequence text, int newCursorPosition) {
        replaceComposing(text.toString());
        composing = "";
        return true;
    }

    @Override
    public boolean setComposingText(CharSequence text, int newCursorPosition) {
        replaceComposing(text.toString());
        composing = text.toString();
        return true;
    }

    @Override
    public boolean finishComposingText() {
        composing = "";
        return true;
    }

    @Override
    public boolean deleteSurroundingText(int beforeLength, int afterLength) {
        for (int i = 0; i < beforeLength; i++) {
            QuadNative.surfaceOnCharacter(BACKSPACE);
        }
        for (int i = 0; i < afterLength; i++) {
            QuadNative.surfaceOnCharacter(DELETE);
        }
        return true;
    }

    // Keyboards that count in characters rather than UTF-16 units: the game's
    // fields count characters too.
    @Override
    public boolean deleteSurroundingTextInCodePoints(int beforeLength, int afterLength) {
        return deleteSurroundingText(beforeLength, afterLength);
    }

    @Override
    public boolean performEditorAction(int actionCode) {
        enter();
        return true;
    }

    /** Types `text` in place of the composing text, from where they differ. */
    private void replaceComposing(String text) {
        int same = 0;
        while (same < composing.length() && same < text.length()
                && composing.charAt(same) == text.charAt(same)) {
            same++;
        }
        // Never split a character made of two UTF-16 units.
        if (same > 0 && Character.isHighSurrogate(composing.charAt(same - 1))) {
            same--;
        }
        int erase = composing.codePointCount(same, composing.length());
        for (int i = 0; i < erase; i++) {
            QuadNative.surfaceOnCharacter(UNCOMPOSE);
        }
        text.substring(same).codePoints().forEach(c -> {
            if (c == '\n') {
                enter();
            } else {
                QuadNative.surfaceOnCharacter(c);
            }
        });
    }

    private static void enter() {
        QuadNative.surfaceOnKeyDown(KeyEvent.KEYCODE_ENTER);
        QuadNative.surfaceOnKeyUp(KeyEvent.KEYCODE_ENTER);
    }
}
