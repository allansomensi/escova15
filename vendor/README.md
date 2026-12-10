# Vendored crates

Patched copies of two crates the game uses through macroquad, taken in through
`[patch.crates-io]` in the workspace `Cargo.toml`.

## quad-snd

quad-snd 0.2.8 with a Windows output that reopens itself: see
[`quad-snd/README.md`](quad-snd/README.md).

## miniquad

miniquad 0.4.11 with the fixes made for Snook Legend, the sister game built on the same
engine (they are marked "Snook Legend patch" in the source, and the same copy is used
there). What they do for Escova 15:

- **The screen no longer flickers** (`src/graphics/gl.rs`). Two drawing bugs made the
  picture blink on some computers and not on others, more in the first minutes of a run:
  - macroquad sends the vertices of every batch of a frame through the same buffers, one
    batch after the other. Some drivers (Intel's on Windows above all) then draw earlier
    batches with later vertices: whole panels flash or vanish for a frame. Each update now
    re-specifies the buffer's storage ("orphaning"), so every batch gets its own memory.
  - Deleting a texture now forgets it in miniquad's binding cache. OpenGL gives a deleted
    texture's name to the next one made; the cache still thought that name bound, so the
    new texture could be drawn without being bound (black, or another picture) for a
    frame. The game makes and drops many textures while the art and the decks are still
    being rasterized, which is why the blinking faded the longer the game stayed open.
- **Android** (`src/native/android.rs`, `src/native/egl.rs`, see
  [docs/ANDROID.md](../docs/ANDROID.md)): the first finger is the mouse's left button and a
  second finger freezes it (the game turns macroquad's own emulation off), `order_quit`
  ends the loop, the process ends with the activity, and the GL surface falls back to a
  smaller depth buffer and to no multisampling instead of failing on GPUs that lack the
  exact format.
- **Windows** (`src/native/windows.rs`): the window opens in the middle of the monitor the
  pointer is on, at the same size on a scaled screen (125 %, 150 %…) as on a 100 % one;
  emoji typed from the Win+. panel (UTF-16 surrogate pairs) reach the text fields; the
  mouse's side buttons are reported (`MouseButton::Back` / `Forward`).
- Smaller ones the game does not depend on: depth test without depth writes,
  `glCopyTexSubImage2D` loaded, and a clock that a recorder can hold (`date::set_fixed`).
