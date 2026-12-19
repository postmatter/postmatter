//! wasm-bindgen exports over `client_core`. Binding code only: every function
//! converts arguments, calls the core and converts the result.
#![forbid(unsafe_code)]

use client_core::Core;
use wasm_bindgen::prelude::*;

fn id(s: &str) -> Result<u64, JsError> {
    s.parse().map_err(|_| JsError::new("bad id"))
}

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).expect("view types always serialise")
}

#[wasm_bindgen]
pub struct WebCore(Core);

#[wasm_bindgen]
impl WebCore {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> WebCore {
        WebCore(Core::new())
    }

    /// Apply a WebSocket frame; returns the output as JSON.
    pub fn apply_frame(&mut self, frame: &str) -> Result<String, JsError> {
        let out = self.0.apply_frame(frame).map_err(|e| JsError::new(&e.to_string()))?;
        Ok(json(&out))
    }

    pub fn send(&mut self, channel_id: &str, body: &str, nonce: &str, now: f64) -> Result<String, JsError> {
        Ok(json(&self.0.send(id(channel_id)?, body, nonce, now as i64)))
    }

    pub fn retry(&mut self, nonce: &str) -> String {
        json(&self.0.retry(nonce))
    }

    pub fn connected(&mut self) -> String {
        json(&self.0.connected())
    }

    pub fn open(&mut self, channel_id: &str) -> Result<String, JsError> {
        Ok(json(&self.0.open(id(channel_id)?)))
    }

    pub fn fetch_older(&mut self, channel_id: &str) -> Result<String, JsError> {
        Ok(json(&self.0.fetch_older(id(channel_id)?)))
    }

    pub fn mark_read(&mut self, channel_id: &str) -> Result<String, JsError> {
        Ok(json(&self.0.mark_read(id(channel_id)?)))
    }

    /// The channel view as JSON, for `JSON.parse` on the JS side.
    pub fn view_json(&self, channel_id: &str, limit: u32, now: f64) -> Result<Option<String>, JsError> {
        Ok(self.0.view(id(channel_id)?, limit as usize, now as i64).map(|v| json(&v)))
    }

    pub fn sidebar_json(&self) -> String {
        json(&self.0.sidebar())
    }

    /// The channel view built directly as JS objects.
    #[cfg(feature = "swb")]
    pub fn view_js(&self, channel_id: &str, limit: u32, now: f64) -> Result<JsValue, JsError> {
        let v = self.0.view(id(channel_id)?, limit as usize, now as i64);
        Ok(serde_wasm_bindgen::to_value(&v)?)
    }

    #[cfg(feature = "swb")]
    pub fn apply_frame_js(&mut self, frame: &str) -> Result<JsValue, JsError> {
        let out = self.0.apply_frame(frame).map_err(|e| JsError::new(&e.to_string()))?;
        Ok(serde_wasm_bindgen::to_value(&out)?)
    }
}
