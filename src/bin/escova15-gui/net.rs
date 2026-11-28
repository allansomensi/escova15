//! Conexão com o servidor online em threads separadas (a interface nunca trava).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use escova15::protocol::{encode, ClientMsg, ServerMsg};

pub enum NetEvent {
    Connected,
    Msg(ServerMsg),
    Failed(String),
    Closed,
}

pub struct Net {
    tx: Option<Sender<String>>,
    rx: Receiver<NetEvent>,
    pub connected: bool,
}

impl Net {
    pub fn connect(addr: &str) -> Net {
        let (ev_tx, ev_rx) = channel::<NetEvent>();
        let (out_tx, out_rx) = channel::<String>();
        let addr = addr.trim().to_string();
        thread::spawn(move || {
            let addr = if addr.contains(':') { addr } else { format!("{}:{}", addr, escova15::protocol::DEFAULT_PORT) };
            let sock = match addr.to_socket_addrs().ok().and_then(|mut a| a.next()) {
                Some(a) => a,
                None => {
                    let _ = ev_tx.send(NetEvent::Failed("address".into()));
                    return;
                }
            };
            let stream = match TcpStream::connect_timeout(&sock, Duration::from_secs(6)) {
                Ok(s) => s,
                Err(e) => {
                    let _ = ev_tx.send(NetEvent::Failed(e.to_string()));
                    return;
                }
            };
            let _ = stream.set_nodelay(true);
            let mut w = match stream.try_clone() {
                Ok(w) => w,
                Err(e) => {
                    let _ = ev_tx.send(NetEvent::Failed(e.to_string()));
                    return;
                }
            };
            let _ = ev_tx.send(NetEvent::Connected);
            thread::spawn(move || {
                for line in out_rx {
                    if w.write_all(line.as_bytes()).is_err() {
                        break;
                    }
                }
                let _ = w.shutdown(std::net::Shutdown::Both);
            });
            let mut r = BufReader::new(stream);
            let mut line = String::new();
            loop {
                line.clear();
                match r.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if let Ok(m) = serde_json::from_str::<ServerMsg>(line.trim()) {
                            if ev_tx.send(NetEvent::Msg(m)).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            let _ = ev_tx.send(NetEvent::Closed);
        });
        Net { tx: Some(out_tx), rx: ev_rx, connected: false }
    }

    pub fn send(&self, m: &ClientMsg) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(encode(m));
        }
    }

    pub fn poll(&mut self) -> Vec<NetEvent> {
        let mut out = vec![];
        loop {
            match self.rx.try_recv() {
                Ok(e) => {
                    if matches!(e, NetEvent::Connected) {
                        self.connected = true;
                    }
                    if matches!(e, NetEvent::Closed | NetEvent::Failed(_)) {
                        self.connected = false;
                    }
                    out.push(e);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.connected {
                        self.connected = false;
                        out.push(NetEvent::Closed);
                    }
                    break;
                }
            }
        }
        out
    }

    pub fn close(&mut self) {
        self.tx = None;
        self.connected = false;
    }
}

/// Endereço IP local (para informar aos amigos na rede).
pub fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    s.local_addr().ok().map(|a| a.ip().to_string())
}
