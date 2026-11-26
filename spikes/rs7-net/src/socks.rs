//! A minimal SOCKS5 server (RFC 1928, CONNECT only; RFC 1929 user/password when configured) for the proxy probes.
//! A domain target is redirected to `domain_target`, so a test can prove that the client sent the name (remote DNS)
//! instead of resolving it itself.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// What the proxy saw.
#[derive(Default)]
pub struct Seen {
    /// One entry per CONNECT: `ip:1.2.3.4:80` or `domain:example.invalid:80`.
    pub targets: Mutex<Vec<String>>,
    /// Credentials offered through RFC 1929.
    pub credentials: Mutex<Vec<(String, String)>>,
}

/// A running proxy.
pub struct Socks {
    /// `127.0.0.1:port`.
    pub addr: SocketAddr,
    /// Recorded requests.
    pub seen: Arc<Seen>,
}

/// Starts the proxy. `auth` = required `(user, password)`; `domain_target` = where domain names are connected.
pub fn start(auth: Option<(&str, &str)>, domain_target: SocketAddr) -> Socks {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let seen = Arc::new(Seen::default());
    let auth = auth.map(|(u, p)| (u.to_owned(), p.to_owned()));
    let shared = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (auth, seen) = (auth.clone(), Arc::clone(&shared));
            std::thread::spawn(move || {
                let _ = serve(stream, auth.as_ref(), domain_target, &seen);
            });
        }
    });
    Socks { addr, seen }
}

fn serve(mut client: TcpStream, auth: Option<&(String, String)>, domain_target: SocketAddr, seen: &Seen) -> std::io::Result<()> {
    // Greeting: version, method count, methods.
    let mut head = [0u8; 2];
    client.read_exact(&mut head)?;
    let mut methods = vec![0u8; usize::from(head[1])];
    client.read_exact(&mut methods)?;
    // Pick user/password when required, "no authentication" otherwise.
    let chosen = if auth.is_some() { 0x02 } else { 0x00 };
    if !methods.contains(&chosen) {
        return client.write_all(&[5, 0xFF]);
    }
    client.write_all(&[5, chosen])?;
    if let Some((user, password)) = auth {
        // RFC 1929: version 1, ulen, user, plen, password.
        let mut ver = [0u8; 2];
        client.read_exact(&mut ver)?;
        let mut u = vec![0u8; usize::from(ver[1])];
        client.read_exact(&mut u)?;
        let mut plen = [0u8; 1];
        client.read_exact(&mut plen)?;
        let mut p = vec![0u8; usize::from(plen[0])];
        client.read_exact(&mut p)?;
        let (u, p) = (String::from_utf8_lossy(&u).into_owned(), String::from_utf8_lossy(&p).into_owned());
        let ok = u == *user && p == *password;
        seen.credentials.lock().unwrap().push((u, p));
        client.write_all(&[1, u8::from(!ok)])?;
        if !ok {
            return Ok(());
        }
    }
    // Request: version, command, reserved, address type, address, port.
    let mut req = [0u8; 4];
    client.read_exact(&mut req)?;
    let target = match req[3] {
        0x01 => {
            let mut ip = [0u8; 4];
            client.read_exact(&mut ip)?;
            let mut port = [0u8; 2];
            client.read_exact(&mut port)?;
            let addr = SocketAddr::from((ip, u16::from_be_bytes(port)));
            seen.targets.lock().unwrap().push(format!("ip:{addr}"));
            addr
        }
        0x03 => {
            let mut len = [0u8; 1];
            client.read_exact(&mut len)?;
            let mut name = vec![0u8; usize::from(len[0])];
            client.read_exact(&mut name)?;
            let mut port = [0u8; 2];
            client.read_exact(&mut port)?;
            seen.targets
                .lock()
                .unwrap()
                .push(format!("domain:{}:{}", String::from_utf8_lossy(&name), u16::from_be_bytes(port)));
            domain_target
        }
        _ => return client.write_all(&[5, 8, 0, 1, 0, 0, 0, 0, 0, 0]),
    };
    let upstream = TcpStream::connect(target)?;
    // Success reply with a zero bound address.
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])?;
    // Relay both directions until either side closes.
    let (mut c2, mut u2) = (client.try_clone()?, upstream.try_clone()?);
    let (mut c1, mut u1) = (client, upstream);
    let back = std::thread::spawn(move || {
        let _ = std::io::copy(&mut u2, &mut c2);
        let _ = c2.shutdown(std::net::Shutdown::Both);
    });
    let _ = std::io::copy(&mut c1, &mut u1);
    let _ = u1.shutdown(std::net::Shutdown::Both);
    let _ = back.join();
    Ok(())
}
