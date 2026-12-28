//! What the player asks of the developers' server once in a while, and whose answer a screen
//! waits for: a message to the developers, and the deletion of the account. A server older
//! than either says nothing back, so each gives up after a while.

use escova_core::protocol::ClientMsg;

/// Seconds the server has to answer, and those a connection has to come up first (the free
/// server takes most of a minute to wake).
const ANSWER: f64 = 15.0;
const CONNECT: f64 = 90.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reply {
    /// Nothing asked, or the answer was read.
    #[default]
    None,
    Waiting,
    Done,
    /// Too many of them lately.
    Limited,
    /// Not during a match.
    Busy,
    Failed,
}

/// One request and what became of it.
#[derive(Default)]
pub struct Errand {
    pub reply: Reply,
    /// Not sent yet.
    msg: Option<ClientMsg>,
    until: f64,
}

impl Errand {
    pub fn ask(&mut self, m: ClientMsg, now: f64) {
        *self = Errand { reply: Reply::Waiting, msg: Some(m), until: now + CONNECT };
    }

    pub fn waiting(&self) -> bool {
        self.reply == Reply::Waiting
    }

    /// Whether the server has the request and owes its answer.
    pub fn sent(&self) -> bool {
        self.waiting() && self.msg.is_none()
    }

    /// The server's answer (one that comes after giving up still counts: it is the truth).
    pub fn answer(&mut self, r: Reply) {
        *self = Errand { reply: r, ..Errand::default() };
    }

    /// The connection closed: what it had taken is not answered any more.
    pub fn closed(&mut self) {
        if self.sent() {
            self.answer(Reply::Failed);
        }
    }

    /// Each frame: the message to send now, if any.
    pub fn tick(&mut self, now: f64, online: bool) -> Option<ClientMsg> {
        if !self.waiting() {
            return None;
        }
        if online && self.msg.is_some() {
            self.until = now + ANSWER;
            return self.msg.take();
        }
        if now >= self.until {
            self.answer(Reply::Failed);
        }
        None
    }
}

/// The system the game runs on, as told with a message to the developers.
pub fn platform() -> &'static str {
    match std::env::consts::OS {
        "android" => "Android",
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        os => os,
    }
}

/// Whether the store this copy came from has a page to rate it on (Google Play).
pub fn rates() -> bool {
    cfg!(target_os = "android") || std::env::var_os("ESCOVA_ANDROID").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_waits_for_the_connection_then_for_its_answer() {
        let mut e = Errand::default();
        assert_eq!(e.tick(0.0, true), None);
        e.ask(ClientMsg::DeleteAccount, 0.0);
        // the server is still waking up
        assert_eq!(e.tick(60.0, false), None);
        assert!(e.waiting() && !e.sent());
        // a connection that fails meanwhile loses nothing
        e.closed();
        assert_eq!(e.tick(61.0, true), Some(ClientMsg::DeleteAccount));
        assert_eq!(e.tick(62.0, true), None);
        assert!(e.sent());
        e.answer(Reply::Done);
        assert_eq!(e.tick(500.0, true), None);
        assert_eq!(e.reply, Reply::Done);
    }

    #[test]
    fn a_request_nobody_answers_fails() {
        // never connected
        let mut e = Errand::default();
        e.ask(ClientMsg::DeleteAccount, 0.0);
        e.tick(CONNECT, false);
        assert_eq!(e.reply, Reply::Failed);
        // an older server, which does not know the message
        e.ask(ClientMsg::DeleteAccount, 0.0);
        e.tick(1.0, true);
        e.tick(1.0 + ANSWER, true);
        assert_eq!(e.reply, Reply::Failed);
        // and a connection lost half-way
        e.ask(ClientMsg::DeleteAccount, 0.0);
        e.tick(1.0, true);
        e.closed();
        assert_eq!(e.reply, Reply::Failed);
    }
}
