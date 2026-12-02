//! The debug page: a small HTTP server on localhost that shows the surface,
//! every message it sends and what became of it, and walks a person through
//! the controls one at a time.
//!
//! ```text
//! GET  /         the page
//! GET  /state    what was loaded: the profile, the mapping, the rig (JSON)
//! GET  /events   everything as it happens (server-sent events, JSON)
//! GET  /log      the last events, a JSON object a line
//! POST /guide    "<control id>\n<what to do>": shown on the page
//! POST /result   the page's findings: saved as captures/guided-<time>.json
//! ```
//!
//! shortcut: hand-written HTTP on std, a thread a connection, and events
//! written to each page from the thread that read them; fine for one person
//! on one machine, wrong for anything else.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PAGE: &str = include_str!("ui.html");
/// Events kept for `/log`.
const KEPT: usize = 2000;

pub struct Ui {
    port: u16,
    state: String,
    results: PathBuf,
    pages: Mutex<Vec<TcpStream>>,
    log: Mutex<VecDeque<String>>,
    /// The last `/guide`, for a page opened after it was posted.
    guide: Mutex<Option<String>>,
    /// What the device shows now, a light or a row of its display a key:
    /// told to a page when it opens, so that it starts in step.
    shown: Mutex<BTreeMap<String, String>>,
}

/// `text` as a JSON string.
pub fn js(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn reply(stream: &mut TcpStream, status: &str, kind: &str, body: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Serves the page on `127.0.0.1:port`. `state` is `/state`'s body;
/// `/result` writes into `results`.
pub fn serve(port: u16, state: String, results: PathBuf) -> std::io::Result<Arc<Ui>> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let ui = Arc::new(Ui {
        port,
        state,
        results,
        pages: Mutex::new(Vec::new()),
        log: Mutex::new(VecDeque::new()),
        guide: Mutex::new(None),
        shown: Mutex::new(BTreeMap::new()),
    });
    let shared = ui.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let ui = shared.clone();
            std::thread::spawn(move || {
                let _ = ui.answer(stream);
            });
        }
    });
    Ok(ui)
}

impl Ui {
    /// Tells every open page, and keeps the event for `/log`.
    pub fn emit(&self, json: &str) {
        let mut log = self.log.lock().unwrap();
        if log.len() == KEPT {
            log.pop_front();
        }
        log.push_back(json.to_owned());
        drop(log);
        self.push(json);
    }

    /// What the device now shows at `key` (a light, a row): told to every
    /// open page, and to a page that opens later. Not kept for `/log`: a
    /// blinking light would fill it.
    pub fn shows(&self, key: String, json: String) {
        self.push(&json);
        self.shown.lock().unwrap().insert(key, json);
    }

    /// The output's peak since the last call: told, not kept.
    pub fn level(&self, peak: f32) {
        self.push(&format!("{{\"level\":{peak}}}"));
    }

    fn push(&self, json: &str) {
        let frame = format!("data: {json}\n\n");
        // A page that went away, or stopped reading, is dropped.
        self.pages
            .lock()
            .unwrap()
            .retain_mut(|page| page.write_all(frame.as_bytes()).is_ok());
    }

    fn answer(&self, mut stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let mut words = line.split_whitespace();
        let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let (mut length, mut foreign) = (0_usize, false);
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
                break;
            }
            let Some((name, value)) = header.split_once(':') else {
                continue;
            };
            let value = value.trim();
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.parse().unwrap_or(usize::MAX),
                // Another site's page may not post here.
                "origin" => {
                    foreign = !["127.0.0.1", "localhost"]
                        .iter()
                        .any(|host| value == format!("http://{host}:{}", self.port));
                }
                _ => {}
            }
        }
        if foreign || length > 1 << 20 {
            return reply(&mut stream, "403 Forbidden", "text/plain", "refused\n");
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let body = String::from_utf8_lossy(&body);
        match (method, path) {
            ("GET", "/") => reply(&mut stream, "200 OK", "text/html; charset=utf-8", PAGE),
            ("GET", "/state") => reply(&mut stream, "200 OK", "application/json", &self.state),
            ("GET", "/log") => {
                let mut lines = String::new();
                for event in self.log.lock().unwrap().iter() {
                    lines.push_str(event);
                    lines.push('\n');
                }
                reply(&mut stream, "200 OK", "text/plain", &lines)
            }
            ("GET", "/events") => {
                stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\n\r\n",
                )?;
                if let Some(guide) = self.guide.lock().unwrap().as_deref() {
                    write!(stream, "data: {guide}\n\n")?;
                }
                for shown in self.shown.lock().unwrap().values() {
                    write!(stream, "data: {shown}\n\n")?;
                }
                stream.set_write_timeout(Some(Duration::from_millis(200)))?;
                self.pages.lock().unwrap().push(stream);
                Ok(())
            }
            ("POST", "/guide") => {
                let (control, text) = body.split_once('\n').unwrap_or((&body, ""));
                let guide = format!(
                    "{{\"guide\":{{\"control\":{},\"text\":{}}}}}",
                    js(control.trim()),
                    js(text.trim())
                );
                *self.guide.lock().unwrap() = Some(guide.clone());
                self.emit(&guide);
                reply(&mut stream, "200 OK", "text/plain", "shown\n")
            }
            ("POST", "/result") => {
                let now = SystemTime::now().duration_since(UNIX_EPOCH);
                let name = format!("guided-{}.json", now.map_or(0, |d| d.as_secs()));
                std::fs::create_dir_all(&self.results)?;
                let file = self.results.join(name);
                std::fs::write(&file, body.as_bytes())?;
                println!("the page's findings are in {}", file.display());
                reply(&mut stream, "200 OK", "text/plain", &file.to_string_lossy())
            }
            _ => reply(
                &mut stream,
                "404 Not Found",
                "text/plain",
                "no such thing\n",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_json_string_escapes_what_would_end_it() {
        assert_eq!(js("a\"b\\c\nd"), "\"a\\\"b\\\\c\\u000ad\"");
    }

    #[test]
    fn the_server_shows_a_guide_and_refuses_another_sites_post() {
        // Port 0 would hide the port from the origin check: take a free one.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let ui = serve(port, "{}".into(), std::env::temp_dir()).unwrap();
        let ask = |request: String| {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            answer
        };
        let post = |origin: &str| {
            ask(format!(
                "POST /guide HTTP/1.1\r\n{origin}Content-Length: 15\r\n\r\nfader:0\nsay \"x\""
            ))
        };
        assert!(post("Origin: http://evil.example\r\n").starts_with("HTTP/1.1 403"));
        assert!(ui.log.lock().unwrap().is_empty());
        assert!(post("").starts_with("HTTP/1.1 200"));
        assert_eq!(
            ask("GET /log HTTP/1.1\r\n\r\n".into()).lines().last(),
            Some(r#"{"guide":{"control":"fader:0","text":"say \"x\""}}"#)
        );
    }
}
