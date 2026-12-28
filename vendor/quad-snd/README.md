# quad-snd (patched copy)

This is quad-snd 0.2.8 (MIT/Apache-2.0, by Fedor Logachev) with three changes:

- `src/wasapi_snd.rs`: the Windows output thread no longer panics when the default output
  cannot be opened or stops working. It releases what it holds and tries again, so a device
  that was not ready when the game started (or was unplugged, or woke from sleep) gets sound
  back by itself instead of leaving the game silent until it is restarted.
- `src/alsa_snd.rs`: on Linux, a machine with no sound device (a server, a container, a
  laptop with the card disabled) no longer panics at start: the mixer runs on in silence.
  An error while waiting for the device is recovered (`snd_pcm_recover`) instead of ending
  the sound thread.
- `src/mixer.rs`: a long sound (the music, the Journey's ambiences) is decoded on a thread of
  its own instead of holding the game for several frames; if it is played before it is
  ready, it starts when it is.

The original README follows.

---

# quad-snd

High-level, light-weight, and opinionated audio library.

- [x] Web: WebAudio  
- [x] Android: OpenSLES  
- [x] Linux: Alsa  
- [x] macOS: CoreAudio  
- [x] Windows: Wasapi
- [X] iOS: CoreAudio

Being high-level enough allows `quad-snd` to use very different approaches to each backend. For example, for WebAudio all the playback and mixing is based on Audio nodes, while in OpenSLES `quad-snd` itself is responsible for mixing.

`quad-snd` lacks lots of features and the best way to use the library - either fork a repo and fine-tune it for your needs or just copy-paste some code from certain audio backends.

Biggest difference from any other sound library in rust:  
`quad-snd` is small. Each backend implementation is ~300LoC code and is self sufficient - you can copy-paste the whole thing and run it, (almost)no common code, dependencies or anything like that would be required.

The only dependency is `audrey`. `audrey` helps backends that do not have file parsing functionality (all the platforms but web) to get bytes out of encoded .wav/.ogg. When web is not required - getting rid of `audrey` and use anything else(or nothing at all) for audio decoding is a super easy fix.

## Attribution

While building `quad-snd` I looked into the implementation of the following libraries:

https://github.com/floooh/sokol/blob/master/sokol_audio.h  
https://github.com/norse-rs/audir  
https://github.com/unrust/uni-snd  
