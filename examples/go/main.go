// cryptolisting.ws WebSocket client. Docs: https://cryptolisting.ws/docs/book/code-examples.html
// Install: go get github.com/gorilla/websocket

package main

import (
	"encoding/json"
	"log"
	"math"
	"net/http"
	"time"

	"github.com/gorilla/websocket"
)

const (
	apiKey     = "dsk_your_key_here"
	wsURL      = "wss://jp.cryptolisting.ws"
	maxRetries = 20
)

type Msg struct {
	Type                     string `json:"type"`
	Title                    string `json:"title,omitempty"`
	Ticker                   string `json:"ticker,omitempty"`
	Publisher                string `json:"publisher,omitempty"`
	ListingType              string `json:"listingType,omitempty"`
	DetectedTimestampUs      uint64 `json:"detectedTimestampUs,omitempty"`
	DispatchTimestampUs      uint64 `json:"dispatchTimestampUs,omitempty"`
	AbnormalDetectionLatency bool   `json:"abnormalDetectionLatency,omitempty"`
	Markets                  string `json:"markets,omitempty"` // Upbit spot listings only: "KRW", "KRW,BTC", ...
	Tier                     string `json:"tier,omitempty"`
	AllowedCex               string `json:"allowedCex,omitempty"`
}

func onAnnouncement(m Msg) {
	// Signed on purpose: the result is negative when your clock runs behind.
	networkMs := float64(time.Now().UnixMicro()-int64(m.DispatchTimestampUs)) / 1000
	log.Printf("[%s] %s on %s | %s | network=%.2fms",
		m.ListingType, m.Ticker, m.Publisher, m.Title, networkMs)
	if m.AbnormalDetectionLatency {
		log.Println("⚠ abnormal detection latency — proceed with caution")
	}
}

func main() {
	headers := http.Header{"X-API-Key": {apiKey}}

	for attempt := 0; attempt < maxRetries; attempt++ {
		conn, resp, err := websocket.DefaultDialer.Dial(wsURL, headers)
		if err != nil {
			if resp != nil && resp.StatusCode == 403 {
				log.Println("key invalid")
				return
			}
			log.Printf("dial: %v", err)
			backoff := time.Duration(math.Min(math.Pow(2, float64(attempt)), 300)) * time.Second
			log.Printf("reconnect in %s", backoff)
			time.Sleep(backoff)
			continue
		}

		log.Println("connected")
		attempt = 0

		stop := false
		for {
			_, raw, err := conn.ReadMessage()
			if err != nil {
				if ce, ok := err.(*websocket.CloseError); ok {
					if ce.Text == "key_expired" || ce.Text == "key_invalidated" {
						log.Printf("key invalid: %s", ce.Text)
						stop = true
					} else {
						log.Printf("closed: %s", ce.Text)
					}
				} else {
					log.Printf("read: %v", err)
				}
				break
			}

			var m Msg
			json.Unmarshal(raw, &m)

			switch m.Type {
			case "welcome":
				log.Printf("welcome: tier=%s cex=%s", m.Tier, m.AllowedCex)
				// Ask for a test announcement after 15 s, without pausing the read loop.
				time.AfterFunc(15*time.Second, func() {
					conn.WriteMessage(websocket.TextMessage, []byte(`{"type":"test"}`))
				})
			case "announcement", "test_announcement":
				onAnnouncement(m)
			}
		}
		conn.Close()
		if stop {
			return
		}

		backoff := time.Duration(math.Min(math.Pow(2, float64(attempt)), 300)) * time.Second
		log.Printf("reconnect in %s", backoff)
		time.Sleep(backoff)
	}
}
