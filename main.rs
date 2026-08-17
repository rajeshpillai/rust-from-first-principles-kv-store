// stage 07 — commands from outside, and what can go wrong.
//
// diff against stage-06: the values gained an expiry, and a parser arrived. Input now comes
// from somewhere we do not control, which is the whole reason Result appears.
//
//   rustc --edition 2024 main.rs -o store && ./store
//
// This is the first stage of one program that grows for five lectures. Every stage compiles
// and runs on its own, and `diff` between two stages is exactly what that lecture added.

use std::collections::HashMap;
use std::fmt;
use std::num::ParseIntError;
use std::time::{Duration, Instant};

/// A value, and optionally the moment it stops being visible.
///
/// Expiry is LAZY: the entry stops being RETURNED at its deadline, but it still occupies
/// memory until something overwrites or deletes it. Nothing here sweeps. Redis, which also
/// expires lazily on read, therefore samples keys in the background — without that second
/// half a store full of expired keys never gives the memory back.
struct Entry {
    value: String,
    expires: Option<Instant>,
}

impl Entry {
    fn live(&self) -> bool {
        self.expires.is_none_or(|t| Instant::now() < t)
    }
}

pub struct Store {
    data: HashMap<String, Entry>,
}

impl Store {
    pub fn new() -> Self {
        Store { data: HashMap::new() }
    }

    /// Takes ownership of both, because the store KEEPS them. That is lecture 2's rule
    /// arriving in an API signature for the first time.
    pub fn set(&mut self, key: String, value: String, ttl: Option<Duration>) {
        self.data.insert(key, Entry { value, expires: ttl.map(|d| Instant::now() + d) });
    }

    /// Hands back a borrow. The caller reads it; the store still owns the String.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.data.get(key).filter(|e| e.live()).map(|e| e.value.as_str())
    }

    /// A key that had already expired was not visible, so removing it is not a deletion the
    /// caller can observe. GET answered (nil); DEL must answer 0.
    pub fn del(&mut self, key: &str) -> bool {
        self.data.remove(key).is_some_and(|e| e.live())
    }

    pub fn len(&self) -> usize {
        self.data.values().filter(|e| e.live()).count()
    }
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

pub fn apply(store: &mut Store, cmd: Cmd) -> String {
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

fn main() {
    let mut store = Store::new();

    for line in ["SET user:42 rajesh", "GET user:42", "SET user:43 amit 60",
                 "SET user:43 amit sixty", "GET", "GET user:99",
                 "DROP TABLE users", "DEL user:42", ""] {
        print!("{:<26} ", format!("{line:?}"));
        match parse(line) {
            Ok(cmd) => println!("-> {}", apply(&mut store, cmd)),
            Err(e) => println!("-> ERR {e}"),
        }
    }

    println!();
    for line in ["SET session:1 abc 1", "GET session:1"] {
        print!("{:<26} ", format!("{line:?}"));
        println!("-> {}", apply(&mut store, parse(line).unwrap()));
    }
    println!("{:<26} sleeping 1.2s...", "");
    std::thread::sleep(Duration::from_millis(1200));
    for line in ["GET session:1", "DEL session:1"] {
        print!("{:<26} ", format!("{line:?}"));
        println!("-> {}", apply(&mut store, parse(line).unwrap()));
    }
}
