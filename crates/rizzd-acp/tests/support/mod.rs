//! A raw newline-delimited JSON-RPC peer for protocol tests. Locked with the tests.
#![allow(dead_code)]

use serde_json::{Value, json};
use std::collections::VecDeque;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf};

pub struct Peer {
    lines: tokio::io::Lines<BufReader<ReadHalf<DuplexStream>>>,
    writer: WriteHalf<DuplexStream>,
    /// Messages read while waiting for something else.
    pub inbox: VecDeque<Value>,
}

/// Two connected ends: give `.1` and `.2` to the code under test.
pub fn pipe() -> (Peer, ReadHalf<DuplexStream>, WriteHalf<DuplexStream>) {
    let (ours, theirs) = tokio::io::duplex(1 << 20);
    let (our_read, our_write) = tokio::io::split(ours);
    let (their_read, their_write) = tokio::io::split(theirs);
    (Peer { lines: BufReader::new(our_read).lines(), writer: our_write, inbox: VecDeque::new() }, their_read, their_write)
}

impl Peer {
    pub async fn send(&mut self, v: Value) {
        let mut line = serde_json::to_string(&v).unwrap();
        line.push('\n');
        self.writer.write_all(line.as_bytes()).await.unwrap();
        self.writer.flush().await.unwrap();
    }

    pub async fn read(&mut self) -> Value {
        if let Some(v) = self.inbox.pop_front() {
            return v;
        }
        self.read_wire().await
    }

    async fn read_wire(&mut self) -> Value {
        let line = tokio::time::timeout(Duration::from_secs(10), self.lines.next_line())
            .await
            .expect("peer answered within 10s")
            .expect("read ok")
            .expect("connection open");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("not JSON ({e}): {line}"))
    }

    /// Send a request and wait for its response; anything else read meanwhile
    /// goes to `inbox`.
    pub async fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).await;
        self.response_to(id).await
    }

    pub async fn response_to(&mut self, id: u64) -> Value {
        if let Some(pos) = self.inbox.iter().position(|m| m.get("id") == Some(&json!(id)) && m.get("method").is_none()) {
            return self.inbox.remove(pos).unwrap();
        }
        loop {
            let m = self.read_wire().await;
            if m.get("id") == Some(&json!(id)) && m.get("method").is_none() {
                return m;
            }
            self.inbox.push_back(m);
        }
    }

    pub async fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params})).await;
    }

    /// Wait for the next request or notification named `method`.
    pub async fn expect_method(&mut self, method: &str) -> Value {
        if let Some(pos) = self.inbox.iter().position(|m| m.get("method") == Some(&json!(method))) {
            return self.inbox.remove(pos).unwrap();
        }
        loop {
            let m = self.read_wire().await;
            if m.get("method") == Some(&json!(method)) {
                return m;
            }
            self.inbox.push_back(m);
        }
    }

    pub async fn respond(&mut self, id: &Value, result: Value) {
        self.send(json!({"jsonrpc": "2.0", "id": id, "result": result})).await;
    }

    /// Notifications collected so far with this method.
    pub fn take_notifications(&mut self, method: &str) -> Vec<Value> {
        let (hit, rest): (Vec<Value>, Vec<Value>) =
            self.inbox.drain(..).partition(|m| m.get("method") == Some(&json!(method)) && m.get("id").is_none());
        self.inbox = rest.into();
        hit
    }
}
