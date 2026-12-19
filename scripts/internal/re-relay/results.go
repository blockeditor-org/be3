package main

// Action results the relay answers itself, so a cache hit costs no round trip over the slow link.
//
// A cache-warm build asks GetActionResult for every action, and on each hit reads the Trees of the result's output
// directories with BatchReadBlobs: two round trips, one after the other, per action. buck2 cannot ask about an action
// before it has its dependencies' results, so along the dependency chain the round trips add up: 40 hits in a row on a
// verify's critical path took 21 of its 32 s at 160 ms between question and answer. re-storage has calls only the
// relay makes (projects/monorepo/crates/be-tool-re-storage/proto/relay.proto) that save those round trips:
//
//   - Preload streams the current results clients were given within the server's window, each with its Trees. The
//     relay asks for it as buck2 first calls, which is before buck2 asks about any action, and again once what it
//     holds is older than resultsFor. A GetActionResult for a preloaded action is answered here, and the
//     BatchReadBlobs that follows from the Trees that came with it.
//   - Relay/GetActionResult answers GetActionResult with the Trees, for an action that was not preloaded: one round
//     trip per hit instead of two.
//
// An action result's key is the hash of the action, so a preloaded answer is the one the server would give; what could
// make it wrong is an output the server dropped since. The server counts every output it sends as used when it sends
// it, and keeps what was used within its window (90 minutes, re-storage's --window-minutes), so a result is answered
// from here for at most resultsFor: buck2 then takes its outputs to be held for its cas_ttl_secs (an hour, .buckconfig),
// and the two together stay inside the window. And when the server says a blob is missing, every result naming it is forgotten with it (forgetNaming).
// A miss is never kept: the server is asked every time. A server without these calls answers UNIMPLEMENTED, and the
// relay makes the standard ones.

import (
	"bufio"
	"bytes"
	"compress/gzip"
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"sync"
	"sync/atomic"
	"time"
)

const (
	getResultPath   = "/build.bazel.remote.execution.v2.ActionCache/GetActionResult"
	relayResultPath = "/be3.relay.v1.Relay/GetActionResult"
	preloadPath     = "/be3.relay.v1.Relay/Preload"
	// How long a result the server sent is answered from here without asking it again: with buck2's cas_ttl_secs
	// after it, inside re-storage's window.
	resultsFor = 20 * time.Minute
	// The most bytes of results and blobs held at once; past it, what the server sends is not kept.
	heldBytes         = 512 << 20
	codeUnimplemented = 12
)

type heldResult struct {
	result  []byte    // the ActionResult as the server sent it
	outputs []blobKey // the blobs it names itself: output files, Trees, stdout and stderr
	until   time.Time
}

type actionResults struct {
	mu      sync.Mutex
	now     func() time.Time
	logf    func(format string, args ...any)
	cas     *casCache
	results map[blobKey]heldResult
	blobs   map[blobKey][]byte
	bytes   int
	// When the last preload started; zero while none has, or the last failed before buck2 gave the relay its
	// Authorization header, which a call then brings.
	preloaded time.Time
	// The last preload failed when the relay had no Authorization header to send.
	unauthorized bool
	// Closed when the preload under way ends; nil while none is.
	loading chan struct{}
	// Set once the server answers a relay call UNIMPLEMENTED: it is an older one.
	unsupported atomic.Bool
}

func newActionResults(cas *casCache) *actionResults {
	return &actionResults{now: time.Now, logf: cas.logf, cas: cas, results: map[blobKey]heldResult{}, blobs: map[blobKey][]byte{}}
}

// Answers a call from what the server sent ahead, or with a relay call in its place, and says how ("here", "in part"
// or "relay call"); "" for a call that is the relay's to make. send makes a call to the server: the path, the extra
// headers and the body.
func (a *actionResults) handle(w http.ResponseWriter, r *http.Request, body []byte, send func(path string, header http.Header, body []byte) (*http.Response, string)) string {
	switch r.URL.Path {
	case getResultPath, batchReadPath:
	default:
		return ""
	}
	messages, err := splitMessages(body)
	if err != nil || len(messages) != 1 {
		return ""
	}
	if r.URL.Path == batchReadPath {
		return a.batchRead(w, messages[0], func(request []byte) ([]byte, string, string) {
			return unary(func(body []byte) (*http.Response, string) { return send(r.URL.Path, nil, body) }, frame(request))
		})
	}
	digest, err := firstBytesField(messages[0], 2)
	if err != nil {
		return ""
	}
	action, err := parseDigest(digest)
	if err != nil {
		return ""
	}
	if result, ok := a.result(action); ok {
		writeUnary(w, result)
		return "here"
	}
	// While a preload streams in, what buck2 asks about first is likely on its way: waiting for it costs less than
	// asking the server about each, all at once. It takes a few seconds, and the relay starts it before buck2 asks
	// about any action when the bootstrap says to (-preload).
	if loading := a.waitFor(); loading != nil {
		select {
		case <-loading:
		case <-r.Context().Done():
			return "here"
		}
		if result, ok := a.result(action); ok {
			writeUnary(w, result)
			return "here"
		}
	}
	if a.unsupported.Load() {
		return ""
	}
	accept := http.Header{"Grpc-Accept-Encoding": {"gzip"}}
	reply, code, failure := unaryCompressed(func(body []byte) (*http.Response, string) { return send(relayResultPath, accept, body) }, body)
	switch {
	case code == fmt.Sprint(codeUnimplemented):
		a.unsupported.Store(true)
		a.logf("the server has no relay calls: making the standard ones")
		return ""
	case failure != "" || code != "0":
		passFailure(w, code, failure)
		return "relay call"
	}
	result, err := a.keep([][]byte{reply})
	if err != nil || len(result) != 1 {
		grpcError(w, 13, "re-relay: the server's answer: "+fmt.Sprint(err))
		return "relay call"
	}
	writeUnary(w, result[0])
	return "relay call"
}

// The preload under way, if one is.
func (a *actionResults) waitFor() chan struct{} {
	a.mu.Lock()
	defer a.mu.Unlock()
	return a.loading
}

// A result held and not yet past its time.
func (a *actionResults) result(action blobKey) ([]byte, bool) {
	a.mu.Lock()
	defer a.mu.Unlock()
	held, ok := a.results[action]
	if !ok || a.now().After(held.until) {
		return nil, false
	}
	return held.result, true
}

// Keeps what the server sent, each a ResultWithBlobs: the action's digest (1), its ActionResult (2) and blobs (3), each
// a digest (1) and its data (2). Returns the ActionResults, in order.
func (a *actionResults) keep(sent [][]byte) ([][]byte, error) {
	until := a.now().Add(resultsFor)
	results := make([][]byte, 0, len(sent))
	var outputs []blobKey
	a.mu.Lock()
	defer func() {
		a.mu.Unlock()
		// The server sent them as held, and counts them used.
		a.cas.markPresent(outputs...)
	}()
	for _, message := range sent {
		digest, err := firstBytesField(message, 1)
		if err != nil {
			return nil, err
		}
		action, err := parseDigest(digest)
		if err != nil {
			return nil, err
		}
		result, err := firstBytesField(message, 2)
		if err != nil {
			return nil, err
		}
		named, err := resultOutputs(result)
		if err != nil {
			return nil, err
		}
		results = append(results, result)
		outputs = append(outputs, named...)
		_, blobs, err := splitRepeated(message, 3)
		if err != nil {
			return nil, err
		}
		if a.bytes+len(result) > heldBytes {
			continue
		}
		if old, ok := a.results[action]; ok {
			a.bytes -= len(old.result)
		}
		a.results[action] = heldResult{result: result, outputs: named, until: until}
		a.bytes += len(result)
		for _, blob := range blobs {
			digest, err := firstBytesField(blob, 1)
			if err != nil {
				return nil, err
			}
			key, err := parseDigest(digest)
			if err != nil {
				return nil, err
			}
			data, _ := firstBytesField(blob, 2)
			if _, ok := a.blobs[key]; ok || a.bytes+len(data) > heldBytes {
				continue
			}
			a.blobs[key] = data
			a.bytes += len(data)
		}
	}
	return results, nil
}

// The blobs an ActionResult names itself: output files (2, each with a digest 2), output directories' Trees (3, each
// with a tree digest 3), and its stdout (6) and stderr (8).
func resultOutputs(result []byte) ([]blobKey, error) {
	var keys []blobKey
	add := func(digest []byte) error {
		key, err := parseDigest(digest)
		if err == nil {
			keys = append(keys, key)
		}
		return err
	}
	err := eachField(result, func(number, wireType int, raw, value []byte, varint uint64) error {
		switch number {
		case 2:
			if digest, err := firstBytesField(value, 2); err == nil {
				return add(digest)
			}
		case 3:
			if digest, err := firstBytesField(value, 3); err == nil {
				return add(digest)
			}
		case 6, 8:
			return add(value)
		}
		return nil
	})
	return keys, err
}

// Answers a BatchReadBlobs: instance name (1), digests (2), acceptable compressors (3), digest function (4). The blobs
// held are answered from here and the rest asked of the server, all in one answer: responses (1), each a digest (1),
// its data (2), a status (3) and a compressor (4), left out as identity.
func (a *actionResults) batchRead(w http.ResponseWriter, request []byte, ask func([]byte) ([]byte, string, string)) string {
	rest, digests, err := splitRepeated(request, 2)
	if err != nil {
		return ""
	}
	var answer, missing []byte
	asked := 0
	a.mu.Lock()
	for _, digest := range digests {
		key, err := parseDigest(digest)
		if err != nil {
			a.mu.Unlock()
			return ""
		}
		data, ok := a.blobs[key]
		if !ok {
			missing = appendBytesField(missing, 2, digest)
			asked++
			continue
		}
		var response []byte
		response = appendBytesField(response, 1, digest)
		response = appendBytesField(response, 2, data)
		response = appendBytesField(response, 3, nil) // OK
		answer = appendBytesField(answer, 1, response)
	}
	a.mu.Unlock()
	if asked == len(digests) {
		return "" // none held: the relay makes the call as it is
	}
	if asked > 0 {
		request := append(append([]byte{}, rest...), missing...)
		reply, code, failure := ask(request)
		if failure != "" || code != "0" {
			passFailure(w, code, failure)
			return "in part"
		}
		// Its NOT_FOUNDs are word that a blob is gone, as when the relay passes the call on.
		a.cas.watch(batchReadPath, frame(request)).message(frame(reply))
		answer = append(answer, reply...)
		writeUnary(w, answer)
		return "in part"
	}
	writeUnary(w, answer)
	return "here"
}

// Forgets the results naming any of these blobs, which the server said it lacks; with none named, every result.
func (a *actionResults) forgetNaming(keys ...blobKey) {
	a.mu.Lock()
	defer a.mu.Unlock()
	if len(keys) == 0 {
		a.results = map[blobKey]heldResult{}
		a.blobs = map[blobKey][]byte{}
		a.bytes = 0
		return
	}
	lost := map[blobKey]bool{}
	for _, key := range keys {
		lost[key] = true
		if data, ok := a.blobs[key]; ok {
			delete(a.blobs, key)
			a.bytes -= len(data)
		}
	}
	for action, held := range a.results {
		for _, output := range held.outputs {
			if lost[output] {
				delete(a.results, action)
				a.bytes -= len(held.result)
				break
			}
		}
	}
}

// Starts a preload in the background unless one started within resultsFor, or the server has no relay calls. A
// preload that failed is tried again after resultsFor, or as soon as the relay has an Authorization header if it had
// none: buck2 brings one with its first call.
func (a *actionResults) maybePreload(call func(ctx context.Context, path string, header http.Header, body []byte) (*http.Response, string), authorized bool) {
	if a.unsupported.Load() {
		return
	}
	a.mu.Lock()
	now := a.now()
	again := a.unauthorized && authorized
	if !again && !a.preloaded.IsZero() && now.Sub(a.preloaded) < resultsFor {
		a.mu.Unlock()
		return
	}
	a.preloaded, a.unauthorized = now, false
	loading := make(chan struct{})
	a.loading = loading
	a.mu.Unlock()
	go func() {
		count, size, err := a.preload(call)
		a.mu.Lock()
		a.loading = nil
		a.mu.Unlock()
		close(loading)
		took := a.now().Sub(now).Round(time.Millisecond)
		if err == nil {
			a.logf("preloaded %d action results (%d bytes compressed) in %s", count, size, took)
			return
		}
		a.logf("preloaded %d action results (%d bytes compressed) in %s, then: %v", count, size, took, err)
		if !authorized {
			a.mu.Lock()
			a.unauthorized = true
			a.mu.Unlock()
		}
	}()
}

func (a *actionResults) preload(call func(ctx context.Context, path string, header http.Header, body []byte) (*http.Response, string)) (count, size int, err error) {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Minute)
	defer cancel()
	// PreloadRequest: max_bytes (1), the most this keeps.
	request := frame(appendVarint([]byte{1 << 3}, heldBytes))
	resp, failure := call(ctx, preloadPath, http.Header{"Grpc-Accept-Encoding": {"gzip"}}, request)
	if failure != "" {
		return 0, 0, errors.New(failure)
	}
	defer resp.Body.Close()
	if status := resp.Header.Get("Grpc-Status"); status != "" {
		if status == fmt.Sprint(codeUnimplemented) {
			a.unsupported.Store(true)
		}
		return 0, 0, fmt.Errorf("the server answered %s: %s", status, resp.Header.Get("Grpc-Message"))
	}
	answer := bufio.NewReaderSize(resp.Body, 1<<20)
	for {
		framed, err := readMessage(answer)
		if err == io.EOF {
			break
		}
		if err != nil {
			return count, size, err
		}
		message, err := decompress(framed)
		if err != nil {
			return count, size, err
		}
		// PreloadResponse: results (1).
		_, sent, err := splitRepeated(message, 1)
		if err != nil {
			return count, size, err
		}
		if _, err := a.keep(sent); err != nil {
			return count, size, err
		}
		count += len(sent)
		size += len(framed)
	}
	if status := resp.Trailer.Get("Grpc-Status"); status != "" && status != "0" {
		return count, size, fmt.Errorf("the server answered %s: %s", status, resp.Trailer.Get("Grpc-Message"))
	}
	return count, size, nil
}

// A framed message's bytes, unzipped when its flag says it is compressed (with gzip, the only encoding asked for).
func decompress(framed []byte) ([]byte, error) {
	if framed[0] == 0 {
		return framed[5:], nil
	}
	reader, err := gzip.NewReader(bytes.NewReader(framed[5:]))
	if err != nil {
		return nil, err
	}
	return io.ReadAll(reader)
}

// unary for a call whose answer may be compressed.
func unaryCompressed(send func([]byte) (*http.Response, string), body []byte) ([]byte, string, string) {
	resp, failure := send(body)
	if failure != "" {
		return nil, "", failure
	}
	defer resp.Body.Close()
	if status := resp.Header.Get("Grpc-Status"); status != "" {
		return nil, status, resp.Header.Get("Grpc-Message")
	}
	framed, err := readMessage(bufio.NewReader(resp.Body))
	if err != nil {
		return nil, "", "reading the answer: " + err.Error()
	}
	io.Copy(io.Discard, resp.Body)
	message, err := decompress(framed)
	if err != nil {
		return nil, "", "reading the answer: " + err.Error()
	}
	status := resp.Trailer.Get("Grpc-Status")
	if status == "" {
		status = "0"
	} else if status != "0" {
		return nil, status, resp.Trailer.Get("Grpc-Message")
	}
	return message, status, ""
}
