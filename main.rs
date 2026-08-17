// stage 06 — a store, and three operations.
//
//   rustc --edition 2024 main.rs -o store && ./store
//
// This is the first stage of one program that grows for five lectures. Every stage compiles
// and runs on its own, and `diff` between two stages is exactly what that lecture added.

use std::collections::HashMap;

pub struct Store {
    data: HashMap<String, String>,
}

impl Store {
    pub fn new() -> Self {
        Store { data: HashMap::new() }
    }

    /// Takes ownership of both, because the store KEEPS them. That is lecture 2's rule
    /// arriving in an API signature for the first time.
    pub fn set(&mut self, key: String, value: String) -> Option<String> {
        self.data.insert(key, value)
    }

    /// Hands back a borrow. The caller reads it; the store still owns the String.
    pub fn get(&self, key: &str) -> Option<&String> {
        self.data.get(key)
    }

    pub fn del(&mut self, key: &str) -> Option<String> {
        self.data.remove(key)
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }
}

fn main() {
    let mut store = Store::new();

    println!("set user:42  -> old = {:?}", store.set("user:42".into(), "rajesh".into()));
    println!("set user:42  -> old = {:?}", store.set("user:42".into(), "raj".into()));
    println!("get user:42  -> {:?}", store.get("user:42"));
    println!("get user:99  -> {:?}", store.get("user:99"));
    println!("del user:42  -> {:?}", store.del("user:42"));
    println!("get user:42  -> {:?}", store.get("user:42"));
    println!("\nkeys held: {}", store.len());
}
