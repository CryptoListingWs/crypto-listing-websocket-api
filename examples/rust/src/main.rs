// cryptolisting.ws WebSocket client. Docs: https://cryptolisting.ws/docs/book/code-examples.html
use futures_util::StreamExt;
use serde::Deserialize;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::Message as Ws;

const API_KEY: &str = "dsk_your_key_here";
const WS_URL:  &str = "wss://jp.cryptolisting.ws";
const MAX_RETRIES: u32 = 20;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Msg {
    #[serde(rename = "type")] msg_type: String,
    #[serde(default)] title: String,
    #[serde(default)] ticker: String,
    #[serde(default)] publisher: String,
    #[serde(default)] listing_type: String,
    #[serde(default)] dispatch_timestamp_us: u64,
    #[serde(default)] abnormal_detection_latency: bool,
    /// Upbit spot listings only. `None` = markets not identified, never "no market".
    #[serde(default)] markets: Option<String>,
    #[serde(default)] tier: String,
    #[serde(default)] allowed_cex: String,
}

fn on_announcement(m: &Msg) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros() as i64;
    // Signed on purpose: the result is negative when your clock runs behind.
    let network_ms = (now - m.dispatch_timestamp_us as i64) as f64 / 1000.0;
    println!("[{}] {} on {} | {} | network={:.2}ms",
        m.listing_type, m.ticker, m.publisher, m.title, network_ms);
    if let Some(markets) = &m.markets {
        println!("  markets: {markets}");
    }
    if m.abnormal_detection_latency {
        println!("  ⚠ abnormal detection latency — proceed with caution");
    }
}

#[tokio::main]
async fn main() {
    let mut attempt = 0u32;
    while attempt < MAX_RETRIES {
        // Fills in the WebSocket headers (Host, Upgrade, key...) from the URL.
        let mut req = WS_URL.into_client_request().unwrap();
        req.headers_mut().insert("X-API-Key", API_KEY.parse().unwrap());

        let ws = match connect_async(req).await {
            Ok((ws, _)) => ws,
            Err(e) => {
                eprintln!("dial: {e}");
                let backoff = Duration::from_secs((2u64.pow(attempt)).min(300));
                tokio::time::sleep(backoff).await;
                attempt += 1;
                continue;
            }
        };

        println!("connected");
        let (_, mut rx) = ws.split();
        let mut stop = false;

        while let Some(frame) = rx.next().await {
            match frame {
                Err(e) => { eprintln!("read: {e}"); break; }
                Ok(Ws::Close(Some(CloseFrame { reason, .. }))) => {
                    if reason == "key_expired" || reason == "key_invalidated" {
                        eprintln!("key invalid: {reason}"); stop = true;
                    } else { eprintln!("closed: {reason}"); }
                    break;
                }
                Ok(f) => {
                    if let Ok(text) = f.to_text() {
                        if let Ok(m) = serde_json::from_str::<Msg>(text) {
                            match m.msg_type.as_str() {
                                "welcome" => {
                                    attempt = 0; // accepted by the server: count failures from zero again
                                    println!("welcome: tier={} cex={}", m.tier, m.allowed_cex);
                                }
                                "announcement" | "test_announcement" => on_announcement(&m),
                                _ => {}
                            }
                        }
                    }
                }
            }
        }

        if stop { return; }
        let backoff = Duration::from_secs((2u64.pow(attempt)).min(300));
        tokio::time::sleep(backoff).await;
        attempt += 1;
    }
}
