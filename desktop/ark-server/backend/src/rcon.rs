//! Source RCON, which ARK uses for its remote console. One TCP connection, password first.
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub const AUTH: i32 = 3;
pub const EXEC: i32 = 2;
pub const AUTH_RESPONSE: i32 = 2;
pub const RESPONSE: i32 = 0;

#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    pub id: i32,
    pub kind: i32,
    pub body: String,
}

/// length (not counting itself), id, type, body, two zero bytes; all numbers little-endian.
pub fn encode(id: i32, kind: i32, body: &str) -> Vec<u8> {
    let len = 4 + 4 + body.len() + 2;
    let mut v = Vec::with_capacity(len + 4);
    v.extend_from_slice(&(len as i32).to_le_bytes());
    v.extend_from_slice(&id.to_le_bytes());
    v.extend_from_slice(&kind.to_le_bytes());
    v.extend_from_slice(body.as_bytes());
    v.extend_from_slice(&[0, 0]);
    v
}

/// Reads one packet from the front of `buf`: the packet and how many bytes it used.
/// `Ok(None)` means more bytes are needed.
pub fn decode(buf: &[u8]) -> Result<Option<(Packet, usize)>, String> {
    if buf.len() < 4 { return Ok(None); }
    let len = i32::from_le_bytes(buf[0..4].try_into().unwrap());
    if !(10..=1024 * 1024).contains(&len) { return Err(format!("The server sent a broken reply (length {len}).")); }
    let total = 4 + len as usize;
    if buf.len() < total { return Ok(None); }
    let id = i32::from_le_bytes(buf[4..8].try_into().unwrap());
    let kind = i32::from_le_bytes(buf[8..12].try_into().unwrap());
    let body = String::from_utf8_lossy(&buf[12..total - 2]).into_owned();
    Ok(Some((Packet { id, kind, body }, total)))
}

pub struct Rcon {
    stream: TcpStream,
    pending: Vec<u8>,
    next_id: i32,
}

impl Rcon {
    pub fn connect(host: &str, port: u16, password: &str, timeout: Duration) -> Result<Rcon, String> {
        let addr = (host, port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("No address for the remote console.")?;
        let stream = TcpStream::connect_timeout(&addr, timeout)
            .map_err(|_| "The remote console is not answering. The server may still be starting.".to_string())?;
        stream.set_read_timeout(Some(timeout)).ok();
        stream.set_write_timeout(Some(timeout)).ok();
        let _ = stream.set_nodelay(true);
        let mut rcon = Rcon { stream, pending: Vec::new(), next_id: 1 };
        rcon.send(1, AUTH, password)?;
        // Some servers send an empty reply first; the one with type 2 decides.
        loop {
            let p = rcon.read_packet(timeout)?.ok_or("The remote console did not answer the password.")?;
            if p.kind == AUTH_RESPONSE {
                if p.id == -1 { return Err("The remote console refused the admin password.".into()); }
                break;
            }
        }
        rcon.next_id = 2;
        Ok(rcon)
    }

    fn send(&mut self, id: i32, kind: i32, body: &str) -> Result<(), String> {
        self.stream.write_all(&encode(id, kind, body)).map_err(|e| format!("The remote console connection broke: {e}"))
    }

    fn read_packet(&mut self, wait: Duration) -> Result<Option<Packet>, String> {
        self.stream.set_read_timeout(Some(wait.max(Duration::from_millis(1)))).ok();
        loop {
            if let Some((p, used)) = decode(&self.pending)? {
                self.pending.drain(..used);
                return Ok(Some(p));
            }
            let mut chunk = [0u8; 4096];
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err("The remote console closed the connection.".into()),
                Ok(n) => self.pending.extend_from_slice(&chunk[..n]),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Ok(None),
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    /// Runs one command and returns what the server printed.
    pub fn exec(&mut self, command: &str) -> Result<String, String> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(2);
        self.send(id, EXEC, command)?;
        let mut out = String::new();
        let first = self.read_packet(Duration::from_secs(8))?.ok_or("The server did not answer the command.")?;
        if first.id == id { out.push_str(&first.body); }
        // Long answers arrive in several packets; a short quiet gap means that was all.
        while let Some(p) = self.read_packet(Duration::from_millis(150))? {
            if p.id == id { out.push_str(&p.body); }
        }
        Ok(out.trim_end().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn encodes_the_documented_layout() {
        // "hi": length 4+4+2+2 = 12, id 7, type 2, body, two zeros.
        assert_eq!(encode(7, EXEC, "hi"), vec![12, 0, 0, 0, 7, 0, 0, 0, 2, 0, 0, 0, b'h', b'i', 0, 0]);
        assert_eq!(encode(-1, AUTH, "")[..4], [10, 0, 0, 0]);
    }

    #[test]
    fn decodes_and_waits_for_more() {
        let bytes = encode(5, RESPONSE, "hello");
        assert_eq!(decode(&bytes[..3]).unwrap(), None);
        assert_eq!(decode(&bytes[..bytes.len() - 1]).unwrap(), None);
        let (p, used) = decode(&bytes).unwrap().unwrap();
        assert_eq!((p.id, p.kind, p.body.as_str(), used), (5, RESPONSE, "hello", bytes.len()));
        let mut two = bytes.clone();
        two.extend(encode(6, RESPONSE, "x"));
        let (_, used) = decode(&two).unwrap().unwrap();
        assert_eq!(decode(&two[used..]).unwrap().unwrap().0.body, "x");
        assert!(decode(&[0xff, 0xff, 0xff, 0x7f, 0, 0, 0, 0]).is_err());
    }

    /// A tiny fake server: checks the password and answers `ListPlayers`.
    fn fake(password: &'static str) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 512];
            loop {
                let n = s.read(&mut chunk).unwrap_or(0);
                if n == 0 { return; }
                buf.extend_from_slice(&chunk[..n]);
                while let Some((p, used)) = decode(&buf).unwrap() {
                    buf.drain(..used);
                    let reply = if p.kind == AUTH {
                        encode(if p.body == password { p.id } else { -1 }, AUTH_RESPONSE, "")
                    } else {
                        encode(p.id, RESPONSE, "0. Ann, 76561198000000001\n1. Bob, 76561198000000002")
                    };
                    s.write_all(&reply).unwrap();
                }
            }
        });
        port
    }

    #[test]
    fn talks_to_a_fake_server() {
        let port = fake("secret");
        let mut r = Rcon::connect("127.0.0.1", port, "secret", Duration::from_secs(3)).unwrap();
        assert!(r.exec("ListPlayers").unwrap().contains("Bob"));
        let port = fake("secret");
        let err = Rcon::connect("127.0.0.1", port, "wrong", Duration::from_secs(3)).err().unwrap();
        assert!(err.contains("refused"));
    }
}
