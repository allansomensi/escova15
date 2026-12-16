//! Seals on what the game keeps of the player's progress, so that it is the game that wrote
//! it: the save on disk, the match paused, the backups (sealed: encrypted and signed, a file
//! changed by hand no longer opens), and the progress the account keeps on the server (signed
//! for that account: another account's, or one made up, is refused).
//!
//! The key comes with the build: the game's official builds get it at build time
//! (`ESCOVA_SEAL_KEY`, a secret of the release workflows, never in the sources); a build made
//! from the sources has a key anyone can read, and keeps its progress in a folder of its own
//! (see [`crate::save::data_dir`]) so that neither build ever takes the other's files for
//! damaged ones.
//!
//! This keeps a save from being changed with a text editor or a script. Like every game that
//! keeps its progress on the player's own machine, it cannot stop someone who takes the game
//! itself apart to find its key; the ranking, which other players see, is the server's own.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};

/// What every sealed file starts with.
const MAGIC: &str = "escova15-sealed-1:";

/// The build's secret as the build was given it: the release's, or one anyone can read in a
/// build from the sources. Only the build reads it (see [`HIDDEN`]).
const GIVEN: &[u8] = match option_env!("ESCOVA_SEAL_KEY") {
    Some(k) if !k.is_empty() => k.as_bytes(),
    _ => b"escova15: a build from the sources, sealed with a key anyone can read",
};

/// A byte of the mask the secret is kept under.
const fn mask(i: usize) -> u8 {
    let mut z = (i as u64).wrapping_add(0x2545_F491_4F6C_DD1D).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) as u8
}

const fn hide<const N: usize>(given: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0;
    while i < N {
        out[i] = given[i] ^ mask(i);
        i += 1;
    }
    out
}

/// The secret as the program keeps it: masked, so that it is not one of the program's texts
/// (which someone could try one by one).
static HIDDEN: [u8; GIVEN.len()] = hide(GIVEN);

/// The build's secret.
fn secret() -> Vec<u8> {
    // (kept from the optimizer, which could otherwise work it out ahead and keep it plain)
    std::hint::black_box(&HIDDEN).iter().enumerate().map(|(i, b)| b ^ mask(i)).collect()
}

/// An official build (its key is the release's secret).
pub fn official() -> bool {
    option_env!("ESCOVA_SEAL_KEY").is_some_and(|k| !k.is_empty())
}

/// The key for one use of a seal (a save never opens as a backup or a paused match).
fn key(purpose: &str) -> [u8; 32] {
    let k = hmac::Key::new(hmac::HMAC_SHA256, &secret());
    let tag = hmac::sign(&k, format!("escova15/{purpose}").as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(&tag.as_ref()[..32]);
    out
}

fn aead(purpose: &str) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &key(purpose)).expect("a 32-byte key"))
}

/// A nonce never used before (random; failing that, from the time and a count).
fn nonce() -> [u8; NONCE_LEN] {
    let mut n = [0u8; NONCE_LEN];
    if SystemRandom::new().fill(&mut n).is_err() {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
        n[..8].copy_from_slice(&t.to_le_bytes());
        n[8..].copy_from_slice(&COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_le_bytes());
    }
    n
}

/// `text` sealed for `purpose`.
pub fn seal(purpose: &str, text: &str) -> String {
    let n = nonce();
    let mut buf = text.as_bytes().to_vec();
    aead(purpose).seal_in_place_append_tag(Nonce::assume_unique_for_key(n), Aad::from(purpose.as_bytes()), &mut buf).expect("a message this small seals");
    let mut raw = n.to_vec();
    raw.extend_from_slice(&buf);
    format!("{MAGIC}{}", B64.encode(raw))
}

/// What opening a file found.
#[derive(Debug, PartialEq, Eq)]
pub enum Opened {
    /// Sealed by this build, untouched: what it holds.
    Good(String),
    /// Not sealed (written before seals, or by hand).
    Plain,
    /// Sealed, but changed since, damaged, or sealed by another build (or for another use).
    Bad,
}

/// Opens what [`seal`] made for `purpose`.
pub fn open(purpose: &str, text: &str) -> Opened {
    let Some(body) = text.trim_end().strip_prefix(MAGIC) else {
        return Opened::Plain;
    };
    let Ok(raw) = B64.decode(body) else { return Opened::Bad };
    if raw.len() < NONCE_LEN {
        return Opened::Bad;
    }
    let (n, sealed) = raw.split_at(NONCE_LEN);
    let Ok(n) = Nonce::try_assume_unique_for_key(n) else { return Opened::Bad };
    let mut buf = sealed.to_vec();
    match aead(purpose).open_in_place(n, Aad::from(purpose.as_bytes()), &mut buf) {
        Ok(plain) => String::from_utf8(plain.to_vec()).map_or(Opened::Bad, Opened::Good),
        Err(_) => Opened::Bad,
    }
}

/// The signature of `text` for an account (`who`: its token), for `purpose`.
pub fn sign(purpose: &str, who: &str, text: &str) -> String {
    let k = hmac::Key::new(hmac::HMAC_SHA256, &key(purpose));
    let mut ctx = hmac::Context::with_key(&k);
    ctx.update(who.as_bytes());
    ctx.update(b"\n");
    ctx.update(text.as_bytes());
    ctx.sign().as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `sig` is [`sign`]'s for this account and text (in constant time).
pub fn verify(purpose: &str, who: &str, text: &str, sig: &str) -> bool {
    let Some(tag) = (0..sig.len()).step_by(2).map(|i| sig.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect::<Option<Vec<u8>>>() else {
        return false;
    };
    let k = hmac::Key::new(hmac::HMAC_SHA256, &key(purpose));
    let mut msg = who.as_bytes().to_vec();
    msg.push(b'\n');
    msg.extend_from_slice(text.as_bytes());
    hmac::verify(&k, &msg, &tag).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_text_opens_and_a_changed_one_does_not() {
        let text = r#"{"coins":120,"level":3}"#;
        let s = seal("save", text);
        assert!(s.starts_with(MAGIC) && !s.contains("coins"), "the text is not readable in the file");
        assert_eq!(open("save", &s), Opened::Good(text.into()));
        // two seals of the same text differ (a new nonce each time), both open
        assert_ne!(seal("save", text), s);
        // for another use, it does not open
        assert_eq!(open("match", &s), Opened::Bad);
        // any byte changed: it does not open
        let body = s.strip_prefix(MAGIC).unwrap();
        let mut raw = B64.decode(body).unwrap();
        for i in [0, NONCE_LEN, raw.len() / 2, raw.len() - 1] {
            raw[i] ^= 1;
            assert_eq!(open("save", &format!("{MAGIC}{}", B64.encode(&raw))), Opened::Bad, "byte {i}");
            raw[i] ^= 1;
        }
        assert_eq!(open("save", &format!("{MAGIC}{}", B64.encode(&raw[..raw.len() - 3]))), Opened::Bad);
        assert_eq!(open("save", &format!("{MAGIC}not base64!")), Opened::Bad);
        assert_eq!(open("save", text), Opened::Plain);
    }

    #[test]
    fn the_secret_is_kept_masked() {
        assert_eq!(secret(), GIVEN);
        assert!(!HIDDEN.windows(8).any(|w| GIVEN.windows(8).any(|g| g == w)));
    }

    #[test]
    fn a_signature_holds_for_its_account_and_text_only() {
        let sig = sign("cloud", "token-a", "{\"coins\":5}");
        assert!(verify("cloud", "token-a", "{\"coins\":5}", &sig));
        assert!(!verify("cloud", "token-b", "{\"coins\":5}", &sig));
        assert!(!verify("cloud", "token-a", "{\"coins\":6}", &sig));
        assert!(!verify("save", "token-a", "{\"coins\":5}", &sig));
        assert!(!verify("cloud", "token-a", "{\"coins\":5}", "00"));
        assert!(!verify("cloud", "token-a", "{\"coins\":5}", "zz"));
        assert!(!verify("cloud", "token-a", "{\"coins\":5}", ""));
    }
}
