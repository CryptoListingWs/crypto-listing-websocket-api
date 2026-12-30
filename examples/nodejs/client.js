// cryptolisting.ws WebSocket client. Docs: https://cryptolisting.ws/docs/book/code-examples.html
// Install: npm install ws
const WebSocket = require("ws");

const API_KEY = "dsk_your_key_here";
const WS_URL = "wss://jp.cryptolisting.ws";
// Filter exchanges (optional):
// const WS_URL = "wss://jp.cryptolisting.ws?cex=binance,upbit";

const MAX_RETRIES = 20;

function onAnnouncement(msg) {
  const nowUs = Date.now() * 1000;
  const networkMs = (nowUs - msg.dispatchTimestampUs) / 1000;
  console.log(`[${msg.listingType}] ${msg.ticker} on ${msg.publisher}`);
  console.log(`  ${msg.title}`);
  console.log(`  network=${networkMs.toFixed(2)}ms`);
  if (msg.abnormalDetectionLatency) console.log("  ⚠ abnormal detection latency — proceed with caution");
}

function connect(attempt = 0) {
  if (attempt >= MAX_RETRIES) return console.log("max retries");

  const ws = new WebSocket(WS_URL, { headers: { "X-API-Key": API_KEY } });

  ws.on("open", () => console.log("connected"));

  ws.on("message", (data) => {
    const msg = JSON.parse(data);

    if (msg.type === "welcome") {
      attempt = 0; // accepted by the server: count failures from zero again
      console.log(`welcome: tier=${msg.tier} cex=${msg.allowedCex}`);
      setTimeout(() => ws.send(JSON.stringify({ type: "test" })), 15_000);
    } else if (msg.type === "announcement" || msg.type === "test_announcement") {
      if (msg.type === "test_announcement") process.stdout.write("[TEST] ");
      onAnnouncement(msg);
    }
  });

  ws.on("close", (code, reason) => {
    const r = reason.toString();
    if (r === "key_expired" || r === "key_invalidated") {
      return console.log(`key invalid: ${r}`);
    }
    const backoff = Math.min(2 ** attempt, 300);
    console.log(`closed (${code}); reconnecting in ${backoff}s`);
    setTimeout(() => connect(attempt + 1), backoff * 1000);
  });

  ws.on("error", (err) => console.error("error:", err.message));
}

connect();
