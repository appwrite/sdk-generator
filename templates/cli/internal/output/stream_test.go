package output

import (
	"bytes"
	"strings"
	"testing"
)

func streamOutput(t *testing.T, mode Mode, events [][2]string) string {
	t.Helper()

	var buffer bytes.Buffer
	printer := NewStreamPrinter(&Renderer{Mode: mode, Writer: &buffer})
	for _, event := range events {
		if err := printer.Event(event[0], []byte(event[1])); err != nil {
			t.Fatalf("Event(%q) = %v", event[0], err)
		}
	}
	printer.Close()

	return buffer.String()
}

// Pieces of text sent under one name join into one line under one heading, and
// an event of another kind starts apart from it.
func TestStreamPrinterJoinsText(t *testing.T) {
	got := streamOutput(t, ModeTable, [][2]string{
		{"chunk", `{"content":"Hel"}`},
		{"chunk", `{"content":"lo"}`},
		{"note", `plain text`},
		{"result", `{"total":2,"status":"done"}`},
	})

	for _, want := range []string{"chunk\nHello\n \n", "note\nplain text\n \n", "result\n", "total", "done"} {
		if !strings.Contains(got, want) {
			t.Errorf("output %q does not contain %q", got, want)
		}
	}
	if strings.Count(got, "chunk") != 1 {
		t.Errorf("the heading of a run of text is printed once, got %q", got)
	}
}

// --json and --raw print one object per event, a line each, with the data as
// each mode shows a response: --json leaves empty values out, --raw keeps them.
func TestStreamPrinterJSONLines(t *testing.T) {
	events := [][2]string{
		{"chunk", `{"content":"Hel","note":""}`},
		{"message", `plain text`},
		{"result", `{"total":2,"url":"https://example.com/?a=1&b=2"}`},
	}

	json := streamOutput(t, ModeJSON, events)
	wantJSON := `{"event":"chunk","data":{"content":"Hel"}}` + "\n" +
		`{"event":"message","data":"plain text"}` + "\n" +
		`{"event":"result","data":{"total":2,"url":"https://example.com/?a=1&b=2"}}` + "\n"
	if json != wantJSON {
		t.Errorf("--json printed\n%s\nwant\n%s", json, wantJSON)
	}

	raw := streamOutput(t, ModeRaw, events)
	if !strings.HasPrefix(raw, `{"event":"chunk","data":{"content":"Hel","note":""}}`+"\n") {
		t.Errorf("--raw printed\n%s", raw)
	}
}

// A secret is masked in an event as it is in a response.
func TestStreamPrinterRedactsSecrets(t *testing.T) {
	got := streamOutput(t, ModeJSON, [][2]string{{"result", `{"secret":"super-secret-value","name":"key"}`}})
	if strings.Contains(got, "super-secret-value") {
		t.Errorf("the secret was printed: %s", got)
	}
}
