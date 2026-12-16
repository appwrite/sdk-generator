package output

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/jsonx"
)

// StreamPrinter prints the events of a streamed response as they arrive.
//
// --json and --raw print one JSON object per event, each on a line of its own,
// so the output can be piped while the stream is still open:
//
//	{"event":"progress","data":{"step":1}}
//
// Otherwise every event is printed under its name. Text is written as it
// comes, so an answer sent piece by piece in many events reads as one, and
// any other data is rendered as the response of a command is.
type StreamPrinter struct {
	renderer *Renderer

	// text names the events whose text is being written, while their line is
	// still open: the next piece of the same name continues it.
	text string
	// printed is set once anything is on screen, and a heading needs a gap.
	printed bool
}

// NewStreamPrinter returns a printer that follows the renderer's mode.
func NewStreamPrinter(renderer *Renderer) *StreamPrinter {
	return &StreamPrinter{renderer: renderer}
}

// Event prints one event: its name, and its data as the server sent it.
func (p *StreamPrinter) Event(name string, data []byte) error {
	writer := p.renderer.Writer
	if writer == nil {
		return nil
	}

	value, err := DecodeOrdered(data)
	if err != nil {
		// Data that is not JSON is the text itself.
		value = string(data)
	}
	redactor := &Redactor{ShowSecrets: p.renderer.ShowSecrets}
	value = redactor.Mask(value, "")

	if p.renderer.Mode != ModeTable {
		return p.line(writer, name, value)
	}

	if text, ok := eventText(value); ok {
		if p.text != name {
			p.heading(writer, name)
			p.text = name
		}
		_, err := io.WriteString(writer, text)

		return err
	}

	p.heading(writer, name)

	return p.renderer.renderHuman(writer, value)
}

// Close ends the line a text event left open. Call it once the stream is over,
// before anything else is printed.
func (p *StreamPrinter) Close() {
	if p.text == "" || p.renderer.Writer == nil {
		return
	}

	fmt.Fprintln(p.renderer.Writer)
	p.text = ""
}

// line writes an event as one line of JSON, filtered as the mode filters a
// response.
func (p *StreamPrinter) line(writer io.Writer, name string, value any) error {
	if p.renderer.Mode == ModeRaw {
		value = quoteBigIntegers(value)
	} else if object, ok := value.(*jsonx.Object); ok {
		value = FilterData(object)
	}

	var buffer bytes.Buffer
	encoder := json.NewEncoder(&buffer)
	encoder.SetEscapeHTML(false)

	event := struct {
		Event string `json:"event"`
		Data  any    `json:"data"`
	}{name, value}
	if err := encoder.Encode(event); err != nil {
		return err
	}

	_, err := writer.Write(buffer.Bytes())

	return err
}

// heading starts the output of an event with its name, apart from what came
// before it.
func (p *StreamPrinter) heading(writer io.Writer, name string) {
	p.Close()
	if p.printed {
		fmt.Fprintln(writer, " ")
	}

	fmt.Fprintln(writer, sectionStyle.Render(name))
	p.printed = true
}

// eventText returns the text of an event that carries nothing else: data that
// is a string, or an object whose only field is one.
func eventText(value any) (string, bool) {
	if text, ok := value.(string); ok {
		return text, true
	}

	object, ok := value.(*jsonx.Object)
	if !ok || object.Len() != 1 {
		return "", false
	}

	item, _ := object.Get(object.Keys()[0])
	text, ok := item.(string)

	return text, ok
}
