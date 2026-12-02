//! Satu instance saja.
//! Instance pertama membuka port lokal 127.0.0.1 sebagai "kunci" dan menunggu sinyal.
//! Instance kedua cuma mengirim sinyal "tampilkan jendela" ke yang pertama, lalu keluar.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

const PORT: u16 = 47613;
const MSG_SHOW: &[u8] = b"opencld-show\n";
const MSG_PING: &[u8] = b"opencld-ping\n";
const ACK: &[u8] = b"opencld-ok\n";

pub enum Guard {
    /// instance pertama: pegang listener ini
    First(TcpListener),
    /// sudah ada OpenCLD lain yang jalan
    Other,
    /// port dipakai program lain: jalan saja tanpa kunci
    Unlocked,
}

fn addr() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], PORT))
}

/// Kirim pesan ke instance yang sudah jalan. true kalau yang menjawab memang OpenCLD.
fn talk(msg: &[u8]) -> bool {
    let mut s = match TcpStream::connect_timeout(&addr(), Duration::from_millis(600)) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(1200)));
    if s.write_all(msg).is_err() {
        return false;
    }
    let mut buf = [0u8; 32];
    match s.read(&mut buf) {
        Ok(n) => &buf[..n] == ACK,
        Err(_) => false,
    }
}

/// `show` = minta instance lama menampilkan jendela (false untuk start otomatis di tray).
/// `wait` = tunggu sampai 6 detik kalau instance lama sedang menutup (setelah update).
pub fn acquire(show: bool, wait: bool) -> Guard {
    let deadline = Instant::now() + Duration::from_secs(if wait { 6 } else { 0 });
    loop {
        match TcpListener::bind(addr()) {
            Ok(l) => return Guard::First(l),
            Err(_) => {
                if wait && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
                return if talk(if show { MSG_SHOW } else { MSG_PING }) {
                    Guard::Other
                } else {
                    Guard::Unlocked
                };
            }
        }
    }
}

/// Dengarkan sinyal dari instance lain. `on_show` dipanggil tiap ada yang minta tampil.
pub fn serve<F>(listener: TcpListener, on_show: F)
where
    F: Fn() + Send + 'static,
{
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = match stream {
                Ok(s) => s,
                Err(_) => continue,
            };
            let _ = s.set_read_timeout(Some(Duration::from_millis(800)));
            let mut buf = [0u8; 32];
            let n = s.read(&mut buf).unwrap_or(0);
            let msg = &buf[..n];
            if msg == MSG_SHOW || msg == MSG_PING {
                let _ = s.write_all(ACK);
                if msg == MSG_SHOW {
                    on_show();
                }
            }
        }
    });
}
