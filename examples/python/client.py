# cryptolisting.ws WebSocket client. Docs: https://cryptolisting.ws/docs/book/code-examples.html
# Install: pip install "websockets>=15"
import asyncio
import json
import time
import websockets  # websockets>=15

API_KEY = "dsk_your_key_here"
WS_URL  = "wss://jp.cryptolisting.ws"
# Filter exchanges (optional):
# WS_URL = "wss://jp.cryptolisting.ws?cex=binance,upbit"

MAX_RETRIES = 20


def on_announcement(msg: dict):
    now_us = int(time.time() * 1_000_000)
    network_ms = (now_us - msg["dispatchTimestampUs"]) / 1000
    print(f"[{msg['listingType']}] {msg['ticker']} on {msg['publisher']}")
    print(f"  {msg['title']}")
    print(f"  network={network_ms:.2f}ms")
    if msg.get("abnormalDetectionLatency"):
        print("  ⚠ abnormal detection latency — proceed with caution")


async def send_test(ws):
    """Ask for a test announcement after 15 s, without pausing the read loop."""
    await asyncio.sleep(15)
    try:
        await ws.send(json.dumps({"type": "test"}))
    except websockets.ConnectionClosed:
        pass


async def run():
    headers = {"X-API-Key": API_KEY}

    attempt = 0
    while attempt < MAX_RETRIES:
        try:
            # websockets>=14 — the parameter is `additional_headers`.
            # (`extra_headers` was removed in v14; on older versions use that name.)
            async with websockets.connect(WS_URL, additional_headers=headers) as ws:
                print("connected")

                async for raw in ws:
                    msg = json.loads(raw)

                    if msg["type"] == "welcome":
                        attempt = 0  # accepted by the server: count failures from zero again
                        print(f"welcome: tier={msg['tier']} cex={msg['allowedCex']}")
                        test = asyncio.create_task(send_test(ws))  # in the background

                    elif msg["type"] in ("announcement", "test_announcement"):
                        if msg["type"] == "test_announcement":
                            print("[TEST] ", end="")
                        on_announcement(msg)

                # A normal close (code 1000) ends the loop above without an exception.
                if ws.close_reason in ("key_expired", "key_invalidated"):
                    print(f"key invalid: {ws.close_reason}"); return
                print(f"closed: {ws.close_reason}")

        except websockets.ConnectionClosed as e:
            print(f"closed: {e.rcvd.reason if e.rcvd else ''}")

        except websockets.InvalidStatus as e:
            if e.response.status_code in (401, 403):
                print("API key missing, invalid or expired"); return
            print(f"refused: HTTP {e.response.status_code}")

        except Exception as e:
            print(f"error: {e}")

        backoff = min(2 ** attempt, 300)
        print(f"reconnecting in {backoff}s")
        await asyncio.sleep(backoff)
        attempt += 1


if __name__ == "__main__":
    asyncio.run(run())
