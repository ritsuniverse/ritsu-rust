//! Anonymous IRC transport following RitsuTwitchIrcSource (MIT).
use ritsu_contracts::twitch::{valid_user, Link};
use std::{
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::{
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const HOST: &str = "irc.chat.twitch.tv";
pub(super) enum Event {
    Status(&'static str),
    Links(String, Vec<Link>, Instant),
}

pub(super) struct Chat {
    pub channel: String,
    pub events: Receiver<Event>,
    _cancel: mpsc::Sender<()>,
}

impl Chat {
    pub fn start(channel: String) -> Self {
        let (tx, events) = mpsc::sync_channel(64);
        let (_cancel, stop) = mpsc::channel();
        let login = channel.clone();
        std::thread::spawn(move || {
            let mut delay = 1;
            while matches!(stop.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                let _ = tx.try_send(Event::Status("Connecting"));
                let mut joined = false;
                let _ = connect(&login, &stop, &tx, &mut joined);
                if joined {
                    delay = 1;
                }
                let _ = tx.try_send(Event::Status("Retrying"));
                if !matches!(
                    stop.recv_timeout(Duration::from_secs(delay)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
                delay = (delay * 2).min(60);
            }
        });
        Self {
            channel,
            events,
            _cancel,
        }
    }
}

fn connect(
    login: &str,
    stop: &Receiver<()>,
    tx: &SyncSender<Event>,
    joined: &mut bool,
) -> io::Result<()> {
    let running = || matches!(stop.try_recv(), Err(mpsc::TryRecvError::Empty));
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    // Match the catalogue's ring backend. rustls 0.23 marks ring deprecated
    // because it lacks post-quantum groups. Keep standard TLS defaults.
    #[expect(
        deprecated,
        reason = "ring is the selected provider in this locked workspace"
    )]
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let tls = rustls::ClientConnection::new(Arc::new(config), HOST.try_into().unwrap())
        .map_err(io::Error::other)?;
    let socket = (HOST, 6697)
        .to_socket_addrs()?
        .take_while(|_| running())
        .find_map(|addr| TcpStream::connect_timeout(&addr, Duration::from_secs(5)).ok())
        .ok_or(io::ErrorKind::NotConnected)?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    if !running() {
        return Ok(());
    }
    let mut stream = rustls::StreamOwned::new(tls, socket);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos()
        % 90000
        + 10000;
    write!(stream, "NICK justinfan{nonce}\r\nJOIN #{login}\r\n")?;
    stream.flush()?;
    stream.sock.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut chunk = [0; 1024];
    let mut line = Vec::new();
    let mut last = Instant::now();
    while running() && last.elapsed() < Duration::from_secs(360) {
        let n = match stream.read(&mut chunk) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                continue
            }
            Ok(0) => break,
            result => result?,
        };
        last = Instant::now();
        for &b in &chunk[..n] {
            if b != b'\n' {
                if line.len() <= 4096 {
                    line.push(b);
                }
                continue;
            }
            if line.len() <= 4096 {
                if let Ok(text) = std::str::from_utf8(&line) {
                    handle(text.trim_end_matches('\r'), login, &mut stream, tx, joined)?;
                }
            }
            line.clear();
        }
    }
    Ok(())
}

fn handle(
    text: &str,
    login: &str,
    mut writer: impl Write,
    tx: &SyncSender<Event>,
    joined: &mut bool,
) -> io::Result<()> {
    if text.contains(['\r', '\n']) {
        return Ok(());
    }
    if text == "PING" || text.starts_with("PING ") {
        write!(writer, "PONG{}\r\n", &text[4..])?;
        return writer.flush();
    }
    let text = if text.starts_with('@') {
        text.split_once(' ').map_or("", |(_, body)| body)
    } else {
        text
    };
    let Some((prefix, rest)) = text.strip_prefix(':').and_then(|s| s.split_once(' ')) else {
        return Ok(());
    };
    let channel = format!("#{login}");
    let header = rest.split_once(" :").map_or(rest, |(h, _)| h);
    let mut words = header.split_whitespace();
    match words.next() {
        Some("JOIN" | "366") if words.any(|w| w == channel) && !*joined => {
            *joined = true;
            let _ = tx.try_send(Event::Status("Connected"));
        }
        Some("PRIVMSG") if words.next() == Some(&channel) => {
            if let (Some((viewer, _)), Some((_, body))) =
                (prefix.split_once('!'), rest.split_once(" :"))
            {
                if valid_user(viewer) {
                    let links: Vec<_> = body
                        .split_whitespace()
                        .filter_map(Link::parse)
                        .take(10)
                        .collect();
                    if !links.is_empty() {
                        let _ = tx.try_send(Event::Links(
                            viewer.to_ascii_lowercase(),
                            links,
                            Instant::now(),
                        ));
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

#[test]
fn accepts_only_target_chat_and_writes_only_pong() {
    let (tx, rx) = mpsc::sync_channel(4);
    let mut bytes = Vec::new();
    let mut joined = false;
    for line in [
        "PING :tmi.twitch.tv",
        "PING :hello\rJOIN #bad",
        ":server 366 guest #chat :end",
        ":a!b PRIVMSG #other :osu.ppy.sh/b/12",
        "@tags :Test!a PRIVMSG #chat :osu.ppy.sh/b/9",
    ] {
        handle(line, "chat", &mut bytes, &tx, &mut joined).unwrap();
    }
    assert_eq!(bytes, b"PONG :tmi.twitch.tv\r\n");
    assert!(matches!(rx.try_recv(), Ok(Event::Status("Connected"))));
    assert!(
        matches!(rx.try_recv(),Ok(Event::Links(user,links,_)) if user=="test" && links[0].map==Some(9))
    );
    assert!(rx.try_recv().is_err());
}
