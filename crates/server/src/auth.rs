//! Passwords of the accounts that have a user name: Argon2id, stored as a PHC string
//! (`$argon2id$v=19$m=…$salt$hash`), never the password itself.
//!
//! A hash takes tens of milliseconds and some 19 MB, so it runs on the blocking pool, off
//! the state lock, and only a few at a time: a burst of sign-ins waits its turn instead of
//! taking the memory of a small server.

use std::sync::OnceLock;

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use tokio::sync::Semaphore;

/// Hashes computed at the same time.
static SLOTS: Semaphore = Semaphore::const_new(2);
/// Hashes waiting or under way: past them a password is turned away at once (a flood of
/// them must not queue up memory and starve the real sign-ins for minutes).
static QUEUE: Semaphore = Semaphore::const_new(12);

fn hash_now(pass: &str) -> Option<String> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).ok()?;
    let salt = SaltString::encode_b64(&salt).ok()?;
    Argon2::default().hash_password(pass.as_bytes(), &salt).ok().map(|h| h.to_string())
}

fn verify_now(pass: &str, phc: &str) -> bool {
    PasswordHash::new(phc).is_ok_and(|h| Argon2::default().verify_password(pass.as_bytes(), &h).is_ok())
}

/// A hash no password is known for: checked when the user name does not exist, so that
/// answer takes as long as a wrong password and does not tell which names exist.
fn decoy() -> &'static str {
    static DECOY: OnceLock<String> = OnceLock::new();
    DECOY.get_or_init(|| {
        let mut secret = [0u8; 16];
        let _ = getrandom::fill(&mut secret);
        let secret: String = secret.iter().map(|b| format!("{b:02x}")).collect();
        hash_now(&secret).unwrap_or_default()
    })
}

/// The PHC string to store for `pass` (None when the system's random source failed).
pub async fn hash(pass: String) -> Option<String> {
    let _queued = QUEUE.try_acquire().ok()?;
    let _slot = SLOTS.acquire().await.ok()?;
    tokio::task::spawn_blocking(move || hash_now(&pass)).await.ok().flatten()
}

/// Whether `pass` is the password stored as `phc`. With no stored hash (unknown user name)
/// the work is done all the same and the answer is no. None: too many passwords are being
/// checked right now, try again.
pub async fn verify(pass: String, phc: Option<String>) -> Option<bool> {
    let _queued = QUEUE.try_acquire().ok()?;
    let Ok(_slot) = SLOTS.acquire().await else {
        return Some(false);
    };
    tokio::task::spawn_blocking(move || match phc {
        Some(phc) => verify_now(&pass, &phc),
        None => {
            verify_now(&pass, decoy());
            false
        }
    })
    .await
    .ok()
    .or(Some(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_only_opens_with_its_password() {
        let phc = hash_now("correct horse").unwrap();
        assert!(phc.starts_with("$argon2id$"), "{phc}");
        assert!(!phc.contains("correct"));
        assert!(verify_now("correct horse", &phc));
        assert!(!verify_now("correct horsf", &phc));
        assert_ne!(hash_now("correct horse").unwrap(), phc, "every hash has its own salt");
        assert!(!verify_now("anything", "not a hash"));
        assert!(!verify_now("", decoy()));
    }
}
