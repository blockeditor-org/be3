package main

import (
	"bytes"
	"compress/gzip"
	"context"
	"encoding/binary"
	"io"
	"net/http"
	"net/http/httptest"
	"strconv"
	"sync"
	"testing"
)

// An ActionResult with one output directory whose Tree is `tree`, and `stderr` as its stderr.
func actionResult(tree, stderr []byte) []byte {
	directory := appendBytesField(appendBytesField(nil, 1, []byte("out")), 3, tree)
	return appendBytesField(appendBytesField(nil, 3, directory), 8, stderr)
}

func blobMessage(d []byte, data string) []byte {
	return appendBytesField(appendBytesField(nil, 1, d), 2, []byte(data))
}

// A ResultWithBlobs: the action's digest, its result, and blobs.
func resultWithBlobs(action, result []byte, blobs ...[]byte) []byte {
	message := appendBytesField(appendBytesField(nil, 1, action), 2, result)
	for _, blob := range blobs {
		message = appendBytesField(message, 3, blob)
	}
	return message
}

func getResultRequest(action []byte) []byte {
	return frame(appendBytesField(appendBytesField(nil, 1, []byte("main")), 2, action))
}

func batchReadRequest(digests ...[]byte) []byte {
	request := appendBytesField(nil, 1, []byte("main"))
	for _, d := range digests {
		request = appendBytesField(request, 2, d)
	}
	return frame(request)
}

// A gRPC message compressed with gzip, framed with its flag set.
func gzipped(t *testing.T, message []byte) []byte {
	t.Helper()
	var zipped bytes.Buffer
	writer := gzip.NewWriter(&zipped)
	writer.Write(message)
	writer.Close()
	out := make([]byte, 5, 5+zipped.Len())
	out[0] = 1
	binary.BigEndian.PutUint32(out[1:], uint32(zipped.Len()))
	return append(out, zipped.Bytes()...)
}

// A fake server for results.go: answers by path, and records every path it was called on.
type resultsServer struct {
	mu     sync.Mutex
	called []string
	answer func(path string, body []byte) *http.Response
}

func (s *resultsServer) RoundTrip(r *http.Request) (*http.Response, error) {
	body, _ := io.ReadAll(r.Body)
	s.mu.Lock()
	s.called = append(s.called, r.URL.Path)
	s.mu.Unlock()
	return s.answer(r.URL.Path, body), nil
}

func (s *resultsServer) calls() []string {
	s.mu.Lock()
	defer s.mu.Unlock()
	return append([]string{}, s.called...)
}

func status(code int) *http.Response {
	return grpcResponse(http.Header{"Grpc-Status": {strconv.Itoa(code)}}, nil)
}

func ask(server *resultsServer, cache *casCache, results *actionResults, path string, body []byte) *httptest.ResponseRecorder {
	w := httptest.NewRecorder()
	relay(server, "http", "server", cache, results, w, httptest.NewRequest("POST", path, bytes.NewReader(body)))
	return w
}

// The one message of a unary answer.
func answerOf(t *testing.T, w *httptest.ResponseRecorder) []byte {
	t.Helper()
	if code := w.Header().Get("Grpc-Status"); code != "" {
		t.Fatalf("answered status %s: %s", code, w.Header().Get("Grpc-Message"))
	}
	messages, err := splitMessages(w.Body.Bytes())
	if err != nil || len(messages) != 1 {
		t.Fatalf("answered %d messages: %v", len(messages), err)
	}
	return messages[0]
}

// The blobs a BatchReadBlobsResponse answers, by key.
func blobsRead(t *testing.T, response []byte) map[blobKey]string {
	t.Helper()
	_, responses, err := splitRepeated(response, 1)
	if err != nil {
		t.Fatal(err)
	}
	read := map[blobKey]string{}
	for _, entry := range responses {
		d, _ := firstBytesField(entry, 1)
		key, _ := parseDigest(d)
		data, _ := firstBytesField(entry, 2)
		read[key] = string(data)
	}
	return read
}

// The relay's own call, as main.go's serve makes it.
func ownCall(server *resultsServer) func(ctx context.Context, path string, header http.Header, body []byte) (*http.Response, string) {
	return func(ctx context.Context, path string, header http.Header, body []byte) (*http.Response, string) {
		out := httptest.NewRequestWithContext(ctx, "POST", path, nil)
		return call(server, "http", "server", out, body)
	}
}

func TestAPreloadedResultAndItsBlobsAreAnsweredWithoutTheServer(t *testing.T) {
	action, tree, stderr := digest("action", 10), digest("tree", 4), digest("stderr", 7)
	result := actionResult(tree, stderr)
	preloaded := resultWithBlobs(action, result, blobMessage(tree, "TREE"), blobMessage(stderr, "warning"))
	server := &resultsServer{answer: func(path string, body []byte) *http.Response {
		switch path {
		case preloadPath:
			response := appendBytesField(nil, 1, preloaded)
			return &http.Response{StatusCode: 200, Header: http.Header{"Content-Type": {"application/grpc"}},
				Body: io.NopCloser(bytes.NewReader(gzipped(t, response))), Trailer: http.Header{"Grpc-Status": {"0"}}}
		case batchReadPath:
			// Asked only for what was not preloaded.
			messages, _ := splitMessages(body)
			_, asked, _ := splitRepeated(messages[0], 2)
			if len(asked) != 1 {
				t.Errorf("the server was asked for %d blobs, not the one it was not sent", len(asked))
			}
			return grpcResponse(http.Header{}, http.Header{"Grpc-Status": {"0"}},
				appendBytesField(nil, 1, appendBytesField(blobMessage(digest("other", 5), "OTHER"), 3, nil)))
		}
		t.Errorf("the server was called on %s", path)
		return status(13)
	}}
	cache := newCASCache()
	results := newActionResults(cache)
	if count, _, err := results.preload(ownCall(server)); err != nil || count != 1 {
		t.Fatalf("preloaded %d: %v", count, err)
	}

	got := answerOf(t, ask(server, cache, results, getResultPath, getResultRequest(action)))
	if !bytes.Equal(got, result) {
		t.Fatalf("answered %x, not the preloaded result", got)
	}
	read := blobsRead(t, answerOf(t, ask(server, cache, results, batchReadPath, batchReadRequest(tree, stderr))))
	if read["tree/4"] != "TREE" || read["stderr/7"] != "warning" {
		t.Fatalf("read %v", read)
	}
	// One preloaded blob and one that was not: the server is asked for the other alone, and the answers are merged.
	read = blobsRead(t, answerOf(t, ask(server, cache, results, batchReadPath, batchReadRequest(tree, digest("other", 5)))))
	if read["tree/4"] != "TREE" || read["other/5"] != "OTHER" {
		t.Fatalf("read %v", read)
	}
	if calls := server.calls(); len(calls) != 2 || calls[1] != batchReadPath {
		t.Fatalf("the server was called on %v", calls)
	}
	// What the result names, the server holds: FindMissingBlobs about it is answered here.
	if !cache.isPresent("tree/4") {
		t.Fatal("the preloaded result's Tree is not taken to be held")
	}
}

func TestAResultNotPreloadedComesWithItsBlobsInOneCall(t *testing.T) {
	action, tree := digest("action", 10), digest("tree", 4)
	result := actionResult(tree, digest("stderr", 7))
	server := &resultsServer{answer: func(path string, body []byte) *http.Response {
		if path != relayResultPath {
			t.Errorf("the server was called on %s", path)
			return status(13)
		}
		messages, _ := splitMessages(body)
		asked, _ := firstBytesField(messages[0], 2)
		if !bytes.Equal(asked, action) {
			return status(codeNotFound)
		}
		return grpcResponse(http.Header{}, http.Header{"Grpc-Status": {"0"}}, resultWithBlobs(action, result, blobMessage(tree, "TREE")))
	}}
	cache := newCASCache()
	results := newActionResults(cache)
	if got := answerOf(t, ask(server, cache, results, getResultPath, getResultRequest(action))); !bytes.Equal(got, result) {
		t.Fatalf("answered %x", got)
	}
	if read := blobsRead(t, answerOf(t, ask(server, cache, results, batchReadPath, batchReadRequest(tree)))); read["tree/4"] != "TREE" {
		t.Fatalf("read %v", read)
	}
	// A miss is the server's answer, and is not kept: asking again asks the server again.
	for range 2 {
		w := ask(server, cache, results, getResultPath, getResultRequest(digest("unknown", 3)))
		if code := w.Header().Get("Grpc-Status"); code != strconv.Itoa(codeNotFound) {
			t.Fatalf("a miss answered status %q", code)
		}
	}
	if calls := server.calls(); len(calls) != 3 {
		t.Fatalf("the server was called on %v", calls)
	}
}

func TestAServerWithoutRelayCallsIsAskedTheStandardOnes(t *testing.T) {
	result := actionResult(digest("tree", 4), digest("stderr", 7))
	server := &resultsServer{answer: func(path string, body []byte) *http.Response {
		if path != getResultPath {
			return status(codeUnimplemented)
		}
		return grpcResponse(http.Header{}, http.Header{"Grpc-Status": {"0"}}, result)
	}}
	cache := newCASCache()
	results := newActionResults(cache)
	for range 2 {
		if got := answerOf(t, ask(server, cache, results, getResultPath, getResultRequest(digest("action", 10)))); !bytes.Equal(got, result) {
			t.Fatalf("answered %x", got)
		}
	}
	// It asks the relay call once, then only the standard one; and a preload, never.
	results.maybePreload(ownCall(server), true)
	want := []string{relayResultPath, getResultPath, getResultPath}
	if calls := server.calls(); len(calls) != len(want) || calls[0] != want[0] || calls[1] != want[1] || calls[2] != want[2] {
		t.Fatalf("the server was called on %v", calls)
	}
}

func TestAResultIsForgottenWithABlobItNames(t *testing.T) {
	action, tree := digest("action", 10), digest("tree", 4)
	result := actionResult(tree, digest("stderr", 7))
	server := &resultsServer{answer: func(path string, body []byte) *http.Response {
		return grpcResponse(http.Header{}, http.Header{"Grpc-Status": {"0"}}, resultWithBlobs(action, result, blobMessage(tree, "TREE")))
	}}
	cache := newCASCache()
	results := newActionResults(cache)
	cache.onForget = results.forgetNaming
	results.keep([][]byte{resultWithBlobs(action, result, blobMessage(tree, "TREE"))})
	// The server said it lacks the Tree: the result naming it is asked of the server again.
	cache.forget("the test", "tree/4")
	if _, ok := results.result("action/10"); ok {
		t.Fatal("a result naming a blob the server lacks is still answered")
	}
	answerOf(t, ask(server, cache, results, getResultPath, getResultRequest(action)))
	if calls := server.calls(); len(calls) != 1 {
		t.Fatalf("the server was called on %v", calls)
	}
}

func TestALookupWaitsForAPreloadUnderWay(t *testing.T) {
	action := digest("action", 10)
	result := actionResult(digest("tree", 4), digest("stderr", 7))
	release := make(chan struct{})
	server := &resultsServer{answer: func(path string, body []byte) *http.Response {
		if path != preloadPath {
			t.Errorf("the server was called on %s", path)
			return status(13)
		}
		<-release
		return grpcResponse(http.Header{}, http.Header{"Grpc-Status": {"0"}}, appendBytesField(nil, 1, resultWithBlobs(action, result)))
	}}
	cache := newCASCache()
	results := newActionResults(cache)
	results.maybePreload(ownCall(server), true)
	answered := make(chan []byte)
	go func() {
		answered <- answerOf(t, ask(server, cache, results, getResultPath, getResultRequest(action)))
	}()
	close(release)
	if got := <-answered; !bytes.Equal(got, result) {
		t.Fatalf("answered %x", got)
	}
}
