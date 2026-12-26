// A relay between buck2 and the build server for a machine whose way out is an
// HTTPS proxy. buck2's remote execution client dials its gRPC endpoints
// directly and never reads HTTPS_PROXY, so where the proxy is the only way
// out, or the one that adds credentials, buck2 is pointed at this instead:
// it takes gRPC in over cleartext HTTP/2 on localhost and sends each call on
// through the proxy. A proxy that only speaks HTTP/1.1 drops gRPC's
// trailers, so a call that ends without them is given the status the proxy
// left out: the one in its headers when it had nothing else to say, and OK
// when its body arrived whole.
//
//	re-relay serve  -listen 127.0.0.1:18980 -upstream nl.be3.pfg.pw
//	re-relay ensure -listen 127.0.0.1:18980 -upstream nl.be3.pfg.pw -version <hash> -log <path>
//
// ensure returns once a relay of that version is listening, starting one in
// the background if there is none, and replacing one of another version.
//
// -tunnel sends every call over HTTP/2 inside a tunnel of a few long HTTP/1.1
// requests to the upstream's tunnel-server (tunnel.go), for a proxy that
// handles few requests a second:
//
//	re-relay tunnel-server -listen 127.0.0.1:50070 -upstream 127.0.0.1:50052
package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/binary"
	"flag"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"sync/atomic"
	"time"
)

const controlPath = "/__be3-re-relay"

var hopByHop = map[string]bool{
	"Connection":        true,
	"Keep-Alive":        true,
	"Proxy-Connection":  true,
	"Transfer-Encoding": true,
	"Upgrade":           true,
	"Content-Length":    true,
	"Trailer":           true,
}

func main() {
	if len(os.Args) < 2 {
		fail("usage: re-relay serve|ensure|tunnel-server|tunnel-probe [flags]")
	}
	flags := flag.NewFlagSet(os.Args[1], flag.ExitOnError)
	listen := flags.String("listen", "127.0.0.1:18980", "the address buck2 is pointed at")
	upstream := flags.String("upstream", "", "the host the calls go on to, over HTTPS on 443")
	version := flags.String("version", "", "what ensure expects a running relay to answer")
	logPath := flags.String("log", "", "where a relay ensure starts writes its errors")
	connections := flags.Int("connections", 128, "at most this many connections to the upstream at once")
	tunnel := flags.Bool("tunnel", false, "send every call over HTTP/2 through a tunnel to the upstream's tunnel-server")
	preload := flags.Bool("preload", false, "preload the server's action results as it starts (results.go), with BE3_RELAY_AUTHORIZATION as the Authorization header")
	flags.Parse(os.Args[2:])
	if *upstream == "" {
		fail("-upstream is required")
	}
	switch os.Args[1] {
	case "serve":
		serve(*listen, *upstream, *version, *connections, *tunnel, *preload)
	case "ensure":
		ensure(*listen, *upstream, *version, *logPath, *connections, *tunnel, *preload)
	case "tunnel-server":
		serveTunnel(*listen, *upstream)
	case "tunnel-probe":
		probeTunnel(*upstream)
	default:
		fail("usage: re-relay serve|ensure|tunnel-server|tunnel-probe [flags]")
	}
}

func fail(format string, args ...any) {
	fmt.Fprintf(os.Stderr, "re-relay: "+format+"\n", args...)
	os.Exit(1)
}

func ensure(listen, upstream, version, logPath string, connections int, tunnel, preload bool) {
	local := &http.Client{Transport: &http.Transport{Proxy: nil}, Timeout: 5 * time.Second}
	base := "http://" + listen + controlPath
	resp, err := local.Get(base)
	if err == nil {
		body, _ := io.ReadAll(resp.Body)
		resp.Body.Close()
		if resp.StatusCode != http.StatusOK || !strings.HasPrefix(string(body), "be3-re-relay ") {
			fail("%s is taken by something other than the relay", listen)
		}
		if strings.TrimPrefix(string(body), "be3-re-relay ") == version {
			return
		}
		if resp, err := local.Post(base+"/quit", "text/plain", nil); err == nil {
			resp.Body.Close()
		}
	}

	self, err := os.Executable()
	if err != nil {
		fail("%v", err)
	}
	command := exec.Command(self, "serve", "-listen", listen, "-upstream", upstream,
		"-version", version, "-connections", strconv.Itoa(connections), "-tunnel="+strconv.FormatBool(tunnel),
		"-preload="+strconv.FormatBool(preload))
	detach(command)
	if logPath != "" {
		log, err := os.OpenFile(logPath, os.O_CREATE|os.O_WRONLY|os.O_APPEND, 0o644)
		if err != nil {
			fail("%v", err)
		}
		command.Stderr = log
	}
	ready, err := command.StdoutPipe()
	if err != nil {
		fail("%v", err)
	}
	if err := command.Start(); err != nil {
		fail("%v", err)
	}
	line, _ := bufio.NewReader(ready).ReadString('\n')
	if strings.TrimSpace(line) != "ready" {
		fail("the relay did not start; %s says why", logPath)
	}
}

func serve(listen, upstream, version string, connections int, tunnel, preload bool) {
	// The Authorization header buck2 sends, which a tunnel's own requests carry too, and so do the relay's own calls;
	// until buck2's first call, the one the bootstrap gave it, if any.
	authorization := new(atomic.Pointer[string])
	if given := os.Getenv("BE3_RELAY_AUTHORIZATION"); given != "" {
		authorization.Store(&given)
	}
	var transport http.RoundTripper
	scheme := "https"
	plain := &http.Transport{
		Proxy:               http.ProxyFromEnvironment,
		ForceAttemptHTTP2:   true,
		MaxConnsPerHost:     connections,
		MaxIdleConns:        connections,
		MaxIdleConnsPerHost: connections,
		IdleConnTimeout:     90 * time.Second,
		DisableCompression:  true,
	}
	transport = plain
	if tunnel {
		transport = tunnelTransport(upstream, authorization)
		scheme = "http"
	}

	listener, err := net.Listen("tcp", listen)
	if err != nil {
		fail("%v", err)
	}

	mux := http.NewServeMux()
	server := &http.Server{Handler: mux}
	mux.HandleFunc("GET "+controlPath, func(w http.ResponseWriter, r *http.Request) {
		fmt.Fprintf(w, "be3-re-relay %s", version)
	})
	mux.HandleFunc("POST "+controlPath+"/quit", func(w http.ResponseWriter, r *http.Request) {
		listener.Close()
		w.WriteHeader(http.StatusOK)
		go func() {
			server.Shutdown(context.Background())
			os.Exit(0)
		}()
	})
	cache := newCASCache()
	results := newActionResults(cache)
	cache.onForget = results.forgetNaming
	// A call of the relay's own, such as a preload: the server's answer, or why there was none.
	own := func(ctx context.Context, path string, header http.Header, body []byte) (*http.Response, string) {
		out, err := http.NewRequestWithContext(ctx, http.MethodPost, scheme+"://"+upstream+path, nil)
		if err != nil {
			return nil, err.Error()
		}
		out.Header.Set("Content-Type", "application/grpc")
		out.Header.Set("Te", "trailers")
		if a := authorization.Load(); a != nil {
			out.Header.Set("Authorization", *a)
		}
		copyHeaders(out.Header, header)
		return call(transport, scheme, upstream, out, body)
	}
	if preload {
		results.maybePreload(own, authorization.Load() != nil)
	}
	mux.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		if a := r.Header.Get("Authorization"); a != "" {
			authorization.Store(&a)
		}
		if r.URL.Path == getResultPath {
			results.maybePreload(own, authorization.Load() != nil)
		}
		start := time.Now()
		how := relay(transport, scheme, upstream, cache, results, w, r)
		timings.add(r.URL.Path, how, time.Since(start))
	})
	go timings.report()

	server.Protocols = new(http.Protocols)
	server.Protocols.SetHTTP1(true)
	server.Protocols.SetUnencryptedHTTP2(true)

	fmt.Println("ready")
	os.Stdout.Close()
	if err := server.Serve(listener); err != nil && err != http.ErrServerClosed && !isClosed(err) {
		fail("%v", err)
	}
	select {}
}

func isClosed(err error) bool {
	return strings.Contains(err.Error(), "use of closed network connection")
}

// The proxy between here and the build server sometimes answers a call itself, with
// an HTTP error and a page of text, when it could not reach the upstream.
// That is not gRPC, and passed on as it was it read to buck2 as a corrupt
// message and failed the whole build. Every call buck2 makes to remote
// execution is safe to make again - reads, cache lookups, uploads of content
// named by its hash, and Execute, which runs the action again at worst - and
// none streams in both directions, so each request body is read whole first,
// and a call that fails before any of its answer has been passed on is made
// again. One that still fails is UNAVAILABLE, which buck2 knows how to report.
const attempts = 5

// The proxy also cuts every call five minutes after it starts, while the
// action an Execute asked for runs on. So when an Execute's answer breaks off,
// the same Execute is made again: the server joins it to the action already
// running, or answers from the cache once that has finished, and buck2 reads
// the rest of the answer on the call it made. Each message in the answer is a
// whole account of the action, so a repeated one is harmless; only whole
// messages are passed on, so a cut never leaves half of one.
const resumes = 24

var resumable = map[string]bool{
	"/build.bazel.remote.execution.v2.Execution/Execute":       true,
	"/build.bazel.remote.execution.v2.Execution/WaitExecution": true,
}

// Makes, or answers, one of buck2's calls, and says how when results.go answered it.
func relay(transport http.RoundTripper, scheme, upstream string, cache *casCache, results *actionResults, w http.ResponseWriter, r *http.Request) string {
	if r.URL.Path == writePath {
		cache.write(w, r, func(body io.ReaderAt, size int64) (*http.Response, string) {
			return callFrom(transport, scheme, upstream, r, body, size)
		})
		return ""
	}
	body, err := io.ReadAll(r.Body)
	if err != nil {
		grpcError(w, 14, "re-relay: reading the request: "+err.Error())
		return ""
	}
	send := func(body []byte) (*http.Response, string) { return call(transport, scheme, upstream, r, body) }
	// The same call to another path, with headers added.
	sendTo := func(path string, header http.Header, body []byte) (*http.Response, string) {
		out := r.Clone(r.Context())
		out.URL.Path, out.URL.RawPath = path, ""
		for key, values := range header {
			out.Header[key] = values
		}
		return call(transport, scheme, upstream, out, body)
	}
	if how := results.handle(w, r, body, sendTo); how != "" {
		return how
	}
	if cache.handle(w, r, body, send) {
		return ""
	}

	resp, failure := call(transport, scheme, upstream, r, body)
	if failure != "" {
		grpcError(w, 14, "re-relay: "+failure)
		return ""
	}
	defer func() { resp.Body.Close() }()

	// The answer may say a blob the cache took the server to hold is missing.
	watch := cache.watch(r.URL.Path, body)
	copyHeaders(w.Header(), resp.Header)
	if resp.Header.Get("Grpc-Status") != "" {
		watch.ended(resp.Header)
		w.WriteHeader(resp.StatusCode)
		return ""
	}
	w.WriteHeader(resp.StatusCode)

	flusher := w.(http.Flusher)
	answer := bufio.NewReaderSize(resp.Body, 64*1024)
	for resumed := 0; ; {
		message, readErr := readMessage(answer)
		if message != nil {
			watch.message(message)
			if _, err := w.Write(message); err != nil {
				return ""
			}
			flusher.Flush()
		}
		if readErr == io.EOF {
			break
		}
		if readErr == nil {
			continue
		}
		if !resumable[r.URL.Path] || resumed == resumes || r.Context().Err() != nil {
			trailerError(w, "re-relay: "+readErr.Error())
			return ""
		}
		resumed++
		fmt.Fprintf(os.Stderr, "re-relay: %s %s broke off (%v), making it again (%d of %d)\n",
			time.Now().Format(time.RFC3339), r.URL.Path, readErr, resumed, resumes)
		resp.Body.Close()
		resp, failure = call(transport, scheme, upstream, r, body)
		if failure != "" {
			resp = &http.Response{Body: http.NoBody}
			trailerError(w, "re-relay: "+failure)
			return ""
		}
		if status := resp.Header.Get("Grpc-Status"); status != "" {
			watch.ended(resp.Header)
			for _, key := range []string{"Grpc-Status", "Grpc-Message", "Grpc-Status-Details-Bin"} {
				if value := resp.Header.Get(key); value != "" {
					w.Header().Set(http.TrailerPrefix+key, value)
				}
			}
			return ""
		}
		answer = bufio.NewReaderSize(resp.Body, 64*1024)
	}
	watch.ended(resp.Trailer)
	for k, vs := range resp.Trailer {
		for _, v := range vs {
			w.Header().Add(http.TrailerPrefix+k, v)
		}
	}
	if resp.Trailer.Get("Grpc-Status") == "" {
		w.Header().Set(http.TrailerPrefix+"Grpc-Status", "0")
	}
	return ""
}

// A call made until it answers with gRPC, or why it never did.
func call(transport http.RoundTripper, scheme, upstream string, r *http.Request, body []byte) (*http.Response, string) {
	return callFrom(transport, scheme, upstream, r, bytes.NewReader(body), int64(len(body)))
}

// call, with the request's body in the first size bytes of body.
func callFrom(transport http.RoundTripper, scheme, upstream string, r *http.Request, body io.ReaderAt, size int64) (*http.Response, string) {
	for attempt := 1; ; attempt++ {
		resp, failure := roundTrip(transport, scheme, upstream, r, io.NewSectionReader(body, 0, size))
		if failure == "" {
			return resp, ""
		}
		fmt.Fprintf(os.Stderr, "re-relay: %s %s, attempt %d of %d: %s\n",
			time.Now().Format(time.RFC3339), r.URL.Path, attempt, attempts, failure)
		if attempt == attempts {
			return nil, failure
		}
		select {
		case <-r.Context().Done():
			return nil, r.Context().Err().Error()
		case <-time.After(time.Duration(250<<(attempt-1)) * time.Millisecond):
		}
	}
}

// One gRPC message: a flag byte, its length in four, and that many bytes. A
// message cut short is an error, and none of it is returned.
func readMessage(answer *bufio.Reader) ([]byte, error) {
	header := make([]byte, 5)
	if _, err := io.ReadFull(answer, header); err != nil {
		return nil, err
	}
	message := make([]byte, 5+int(binary.BigEndian.Uint32(header[1:])))
	copy(message, header)
	if _, err := io.ReadFull(answer, message[5:]); err != nil {
		if err == io.EOF {
			err = io.ErrUnexpectedEOF
		}
		return nil, err
	}
	return message, nil
}

func trailerError(w http.ResponseWriter, message string) {
	w.Header().Set(http.TrailerPrefix+"Grpc-Status", "14")
	w.Header().Set(http.TrailerPrefix+"Grpc-Message", message)
}

// One attempt at a call: the response when it is gRPC's, or why it is not.
func roundTrip(transport http.RoundTripper, scheme, upstream string, r *http.Request, body io.Reader) (*http.Response, string) {
	out, err := http.NewRequestWithContext(r.Context(), r.Method, scheme+"://"+upstream+r.URL.RequestURI(), body)
	if err != nil {
		return nil, err.Error()
	}
	out.ContentLength = -1
	copyHeaders(out.Header, r.Header)

	resp, err := transport.RoundTrip(out)
	if err != nil {
		return nil, err.Error()
	}
	if resp.StatusCode == http.StatusOK && strings.HasPrefix(resp.Header.Get("Content-Type"), "application/grpc") {
		return resp, ""
	}
	page, _ := io.ReadAll(io.LimitReader(resp.Body, 512))
	resp.Body.Close()
	return nil, fmt.Sprintf("the proxy answered %s: %s", resp.Status, strings.TrimSpace(string(page)))
}

func copyHeaders(to, from http.Header) {
	for k, vs := range from {
		if hopByHop[k] {
			continue
		}
		for _, v := range vs {
			to.Add(k, v)
		}
	}
}

func grpcError(w http.ResponseWriter, code int, message string) {
	w.Header().Set("Content-Type", "application/grpc")
	w.Header().Set("Grpc-Status", strconv.Itoa(code))
	w.Header().Set("Grpc-Message", message)
	w.WriteHeader(http.StatusOK)
}
