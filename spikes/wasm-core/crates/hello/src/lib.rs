#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn echo(s: &str) -> String {
    s.to_owned()
}
