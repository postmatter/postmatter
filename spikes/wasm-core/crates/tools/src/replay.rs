//! Runs a conformance script through the Rust core and prints one JSON line
//! per step. `ts/replay.ts` does the same for the TypeScript core; the two
//! outputs must be byte-identical. Usage: `replay < data/conformance.jsonl`.
#![forbid(unsafe_code)]

use std::io::{BufRead, Write};

use client_core::Core;
use serde_json::Value;

fn id(v: &Value) -> u64 {
    v.as_str().expect("id is a string").parse().expect("id parses")
}

fn main() {
    let mut core = Core::new();
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for line in stdin.lock().lines() {
        let step: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let s = &step;
        let result = match s["op"].as_str().unwrap() {
            "frame" => {
                let frame = serde_json::to_string(&s["data"]).unwrap();
                match core.apply_frame(&frame) {
                    Ok(o) => serde_json::to_string(&o).unwrap(),
                    Err(_) => "\"error\"".to_owned(),
                }
            }
            "send" => serde_json::to_string(&core.send(
                id(&s["channel"]),
                s["body"].as_str().unwrap(),
                s["nonce"].as_str().unwrap(),
                s["now"].as_i64().unwrap(),
            ))
            .unwrap(),
            "retry" => serde_json::to_string(&core.retry(s["nonce"].as_str().unwrap())).unwrap(),
            "connected" => serde_json::to_string(&core.connected()).unwrap(),
            "open" => serde_json::to_string(&core.open(id(&s["channel"]))).unwrap(),
            "fetch_older" => serde_json::to_string(&core.fetch_older(id(&s["channel"]))).unwrap(),
            "mark_read" => serde_json::to_string(&core.mark_read(id(&s["channel"]))).unwrap(),
            "view" => serde_json::to_string(&core.view(
                id(&s["channel"]),
                s["limit"].as_u64().unwrap() as usize,
                s["now"].as_i64().unwrap(),
            ))
            .unwrap(),
            "sidebar" => serde_json::to_string(&core.sidebar()).unwrap(),
            op => panic!("unknown op {op}"),
        };
        writeln!(out, "{result}").unwrap();
    }
}
