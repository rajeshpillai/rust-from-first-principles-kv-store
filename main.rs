// stage 09 — the store, on a socket. Still one connection at a time.
//
//   rustc --edition 2024 -O main.rs -o server && ./server 127.0.0.1:7878 map
//   (then: nc 127.0.0.1 7878, and type SET k v / GET k / QUIT)
//
// diff against stage-08: an accept loop and a line protocol. The store and the command layer
// are untouched. Note what the loop does NOT do — nothing else is read until serve() returns,
// which is the failure this stage exists to show.

use std::collections::HashMap;
use std::fmt;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::num::ParseIntError;
use std::time::{Duration, Instant};

// ── the storage, now an interface ───────────────────────────────────────────
//
// The trait did not arrive because Rust has traits. It arrived because there are two
// implementations and one caller, and without it the caller has to pick one.
//
// Object-safe on purpose: every method takes &self or &mut self, none is generic, none
// returns Self. That is what lets stage 10 hold one as `dyn Store` and choose the backend
// when the program starts rather than when it compiles.

struct Entry {
    value: String,
    expires: Option<Instant>,
}

impl Entry {
    fn new(value: String, ttl: Option<Duration>) -> Self {
        Entry { value, expires: ttl.map(|d| Instant::now() + d) }
    }
    fn live(&self) -> bool {
        self.expires.is_none_or(|t| Instant::now() < t)
    }
}

pub trait Store {
    fn set(&mut self, key: String, value: String, ttl: Option<Duration>);
    fn get(&self, key: &str) -> Option<&str>;
    fn del(&mut self, key: &str) -> bool;
    fn len(&self) -> usize;
    fn name(&self) -> &'static str;
}

#[derive(Default)]
pub struct MapStore { data: HashMap<String, Entry> }

impl Store for MapStore {
    fn set(&mut self, k: String, v: String, ttl: Option<Duration>) {
        self.data.insert(k, Entry::new(v, ttl));
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.data.get(k).filter(|e| e.live()).map(|e| e.value.as_str())
    }
    fn del(&mut self, k: &str) -> bool { self.data.remove(k).is_some_and(|e| e.live()) }
    fn len(&self) -> usize { self.data.values().filter(|e| e.live()).count() }
    fn name(&self) -> &'static str { "MapStore" }
}

/// The one that shows why the first exists: every lookup walks the list.
#[derive(Default)]
pub struct VecStore { data: Vec<(String, Entry)> }

impl Store for VecStore {
    fn set(&mut self, k: String, v: String, ttl: Option<Duration>) {
        let e = Entry::new(v, ttl);
        match self.data.iter_mut().find(|(kk, _)| *kk == k) {
            Some(slot) => slot.1 = e,
            None => self.data.push((k, e)),
        }
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.data.iter().find(|(kk, _)| kk == k).filter(|(_, e)| e.live())
            .map(|(_, e)| e.value.as_str())
    }
    fn del(&mut self, k: &str) -> bool {
        match self.data.iter().position(|(kk, _)| kk == k) {
            Some(i) => self.data.remove(i).1.live(),
            None => false,
        }
    }
    fn len(&self) -> usize { self.data.iter().filter(|(_, e)| e.live()).count() }
    fn name(&self) -> &'static str { "VecStore" }
}

// ── what can go wrong, counted ──────────────────────────────────────────────

#[derive(Debug)]
pub enum CmdError {
    Empty,
    UnknownVerb(String),
    WrongArity { verb: &'static str, want: usize, got: usize },
    BadTtl(ParseIntError),
}

/// What a human reads. Separate from Debug, which is what a developer reads.
impl fmt::Display for CmdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CmdError::Empty => write!(f, "empty command"),
            CmdError::UnknownVerb(v) => write!(f, "unknown verb {v:?}"),
            CmdError::WrongArity { verb, want, got } =>
                write!(f, "{verb} takes {want} argument(s), got {got}"),
            CmdError::BadTtl(e) => write!(f, "ttl is not a number: {e}"),
        }
    }
}

impl std::error::Error for CmdError {}

/// This is what makes `?` work on the parse below. Declared once, here, rather than written
/// out at every call site — and without it, that line does not compile.
impl From<ParseIntError> for CmdError {
    fn from(e: ParseIntError) -> Self {
        CmdError::BadTtl(e)
    }
}

pub enum Cmd {
    Set { key: String, value: String, ttl: Option<u64> },
    Get(String),
    Del(String),
}

pub fn parse(line: &str) -> Result<Cmd, CmdError> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let (verb, args) = parts.split_first().ok_or(CmdError::Empty)?;

    match verb.to_ascii_uppercase().as_str() {
        "SET" => match args {
            [k, v] => Ok(Cmd::Set { key: k.to_string(), value: v.to_string(), ttl: None }),
            [k, v, t] => Ok(Cmd::Set {
                key: k.to_string(),
                value: v.to_string(),
                ttl: Some(t.parse::<u64>()?),
            }),
            _ => Err(CmdError::WrongArity { verb: "SET", want: 2, got: args.len() }),
        },
        "GET" => match args {
            [k] => Ok(Cmd::Get(k.to_string())),
            _ => Err(CmdError::WrongArity { verb: "GET", want: 1, got: args.len() }),
        },
        "DEL" => match args {
            [k] => Ok(Cmd::Del(k.to_string())),
            _ => Err(CmdError::WrongArity { verb: "DEL", want: 1, got: args.len() }),
        },
        _ => Err(CmdError::UnknownVerb(verb.to_string())),
    }
}

pub fn apply(store: &mut dyn Store, cmd: Cmd) -> String {
    match cmd {
        Cmd::Set { key, value, ttl } => {
            store.set(key, value, ttl.map(Duration::from_secs));
            match ttl {
                Some(t) => format!("OK (expires in {t}s)"),
                None => "OK".to_string(),
            }
        }
        Cmd::Get(k) => store.get(&k).unwrap_or("(nil)").to_string(),
        Cmd::Del(k) => if store.del(&k) { "1".into() } else { "0".into() },
    }
}

// ── the accept loop, with nothing hiding it ─────────────────────────────────

fn serve(stream: TcpStream, store: &mut dyn Store) -> io::Result<()> {
    let peer = stream.peer_addr()?;
    println!("[server] {peer} connected");
    // The reader borrows the stream; the writer needs its own handle to the same socket.
    // try_clone does not copy the socket — it dups the file descriptor.
    let mut writer = stream.try_clone()?;
    let reader = BufReader::new(stream);

    for line in reader.lines() {
        let line = line?;                       // a connection can drop mid-stream
        if line.trim().eq_ignore_ascii_case("QUIT") { break; }
        let reply = match parse(&line) {
            Ok(cmd) => apply(store, cmd),
            Err(e) => format!("ERR {e}"),
        };
        writeln!(writer, "{reply}")?;
        writer.flush()?;
    }
    println!("[server] {peer} disconnected");
    Ok(())
}

fn main() -> io::Result<()> {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:7878".into());
    let backend = std::env::args().nth(2).unwrap_or_else(|| "map".into());

    // The run-time choice, in full view. Both arms produce a different concrete type and both
    // coerce to the same Box<dyn Store> — which is the only reason one variable holds either.
    let mut store: Box<dyn Store> = match backend.as_str() {
        "vec" => Box::new(VecStore::default()),
        "map" => Box::new(MapStore::default()),
        other => { eprintln!("unknown backend {other:?} (expected: map, vec)"); std::process::exit(2); }
    };

    let listener = TcpListener::bind(&addr)?;
    println!("[server] listening on {addr}, backend {}, one connection at a time", store.name());

    for stream in listener.incoming() {
        serve(stream?, store.as_mut())?;
    }
    Ok(())
}
