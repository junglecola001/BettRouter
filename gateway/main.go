package main

import (
	"bufio"
	"context"
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net"
	"net/http"
	"net/url"
	"os"
	"strings"
	"sync"
	"time"
)

type bootstrap struct {
	ProtocolVersion int    `json:"protocolVersion"`
	InstanceID      string `json:"instanceId"`
	ListenHost      string `json:"listenHost"`
	ListenPort      int    `json:"listenPort"`
	BootstrapToken  string `json:"bootstrapToken"`
}

type readyResponse struct {
	ProtocolVersion int    `json:"protocolVersion"`
	InstanceID      string `json:"instanceId"`
	State           string `json:"state"`
	ListenURL       string `json:"listenUrl"`
	Capabilities    []string `json:"capabilities"`
	PID             int    `json:"pid"`
}

type providerConfig struct {
	ID       string `json:"id"`
	Name     string `json:"name"`
	Protocol string `json:"protocol"`
	BaseURL  string `json:"baseUrl"`
	Model    string `json:"model"`
	Enabled  bool   `json:"enabled"`
	APIKey   string `json:"apiKey"`
}

type publicProvider struct {
	ID       string `json:"id"`
	Name     string `json:"name"`
	Protocol string `json:"protocol"`
	BaseURL  string `json:"baseUrl"`
	Model    string `json:"model"`
	Enabled  bool   `json:"enabled"`
}

type gateway struct {
	mu        sync.RWMutex
	instance  bootstrap
	providers map[string]providerConfig
	logs      []string
}

type chatRequest struct {
	Model    string            `json:"model"`
	Messages []json.RawMessage `json:"messages"`
	Stream   bool              `json:"stream"`
}

func main() {
	config, err := readBootstrap(os.Stdin)
	if err != nil {
		log.Fatalf("bootstrap failed: %v", err)
	}
	if config.ProtocolVersion != 1 {
		log.Fatalf("unsupported bootstrap protocol version %d", config.ProtocolVersion)
	}
	if config.ListenHost == "" {
		config.ListenHost = "127.0.0.1"
	}

	server := &gateway{
		instance:  config,
		providers: make(map[string]providerConfig),
	}
	mux := http.NewServeMux()
	mux.HandleFunc("/healthz", server.health)
	mux.HandleFunc("/readyz", server.ready)
	mux.HandleFunc("/internal/status", server.status)
	mux.HandleFunc("/internal/providers", server.providersEndpoint)
	mux.HandleFunc("/v1/models", server.models)
	mux.HandleFunc("/v1/chat/completions", server.chatCompletions)

	address := fmt.Sprintf("%s:%d", config.ListenHost, config.ListenPort)
	listener, err := net.Listen("tcp", address)
	if err != nil {
		log.Fatalf("gateway listen failed: %v", err)
	}
	httpServer := &http.Server{
		Addr:              address,
		Handler:           requestLogger(server, mux),
		ReadHeaderTimeout: 10 * time.Second,
	}

	go func() {
		if err := httpServer.Serve(listener); err != nil && !errors.Is(err, http.ErrServerClosed) {
			log.Fatalf("gateway server failed: %v", err)
		}
	}()

	listenURL := fmt.Sprintf("http://%s", listener.Addr().String())
	ready := readyResponse{
		ProtocolVersion: 1,
		InstanceID:      config.InstanceID,
		State:           "ready",
		ListenURL:       listenURL,
		Capabilities:    []string{"direct", "health-check", "openai-chat-stream"},
		PID:             os.Getpid(),
	}
	if err := json.NewEncoder(os.Stdout).Encode(ready); err != nil {
		log.Fatalf("write ready response failed: %v", err)
	}

	<-context.Background().Done()
}

func readBootstrap(reader io.Reader) (bootstrap, error) {
	line, err := bufio.NewReader(reader).ReadString('\n')
	if err != nil {
		return bootstrap{}, err
	}
	var config bootstrap
	if err := json.Unmarshal([]byte(line), &config); err != nil {
		return bootstrap{}, err
	}
	if config.BootstrapToken == "" {
		return bootstrap{}, errors.New("bootstrap token is required")
	}
	return config, nil
}

func requestLogger(server *gateway, next http.Handler) http.Handler {
	return http.HandlerFunc(func(writer http.ResponseWriter, request *http.Request) {
		started := time.Now()
		next.ServeHTTP(writer, request)
		server.addLog(fmt.Sprintf("%s %s %dms", request.Method, request.URL.Path, time.Since(started).Milliseconds()))
	})
}

func (server *gateway) addLog(message string) {
	server.mu.Lock()
	defer server.mu.Unlock()
	server.logs = append(server.logs, message)
	if len(server.logs) > 100 {
		server.logs = server.logs[len(server.logs)-100:]
	}
	log.Print(message)
}

func (server *gateway) health(writer http.ResponseWriter, _ *http.Request) {
	writeJSON(writer, http.StatusOK, map[string]any{"status": "ok"})
}

func (server *gateway) ready(writer http.ResponseWriter, _ *http.Request) {
	writeJSON(writer, http.StatusOK, map[string]any{"status": "ready"})
}

func (server *gateway) status(writer http.ResponseWriter, request *http.Request) {
	if !server.authorized(request) {
		writeError(writer, http.StatusUnauthorized, "UNAUTHORIZED", "未授权的本地网关管理请求", false)
		return
	}
	server.mu.RLock()
	defer server.mu.RUnlock()
	writeJSON(writer, http.StatusOK, map[string]any{
		"state":     "ready",
		"instanceId": server.instance.InstanceID,
		"providers": len(server.providers),
		"logs":      server.logs,
	})
}

func (server *gateway) providersEndpoint(writer http.ResponseWriter, request *http.Request) {
	if !server.authorized(request) {
		writeError(writer, http.StatusUnauthorized, "UNAUTHORIZED", "未授权的本地网关管理请求", false)
		return
	}
	if request.Method == http.MethodGet {
		server.mu.RLock()
		providers := make([]publicProvider, 0, len(server.providers))
		for _, provider := range server.providers {
			providers = append(providers, publicProvider{
				ID: provider.ID, Name: provider.Name, Protocol: provider.Protocol,
				BaseURL: provider.BaseURL, Model: provider.Model, Enabled: provider.Enabled,
			})
		}
		server.mu.RUnlock()
		writeJSON(writer, http.StatusOK, map[string]any{"providers": providers})
		return
	}
	if request.Method != http.MethodPost {
		writer.WriteHeader(http.StatusMethodNotAllowed)
		return
	}
	var provider providerConfig
	if err := json.NewDecoder(io.LimitReader(request.Body, 128*1024)).Decode(&provider); err != nil {
		writeError(writer, http.StatusBadRequest, "INVALID_PROVIDER", "Provider 配置无效", false)
		return
	}
	if provider.ID == "" || provider.BaseURL == "" || provider.Protocol == "" {
		writeError(writer, http.StatusBadRequest, "INVALID_PROVIDER", "Provider 缺少必要字段", false)
		return
	}
	server.mu.Lock()
	server.providers[provider.ID] = provider
	server.mu.Unlock()
	writeJSON(writer, http.StatusOK, map[string]any{"id": provider.ID, "status": "configured"})
}

func (server *gateway) models(writer http.ResponseWriter, request *http.Request) {
	server.mu.RLock()
	defer server.mu.RUnlock()
	data := make([]map[string]any, 0, len(server.providers))
	for _, provider := range server.providers {
		if provider.Enabled {
			data = append(data, map[string]any{"id": provider.Model, "object": "model", "owned_by": provider.Name})
		}
	}
	writeJSON(writer, http.StatusOK, map[string]any{"object": "list", "data": data})
}

func (server *gateway) chatCompletions(writer http.ResponseWriter, request *http.Request) {
	rawBody, err := io.ReadAll(io.LimitReader(request.Body, 32*1024*1024))
	if err != nil {
		writeError(writer, http.StatusBadRequest, "INVALID_REQUEST", "读取请求体失败", false)
		return
	}
	var body chatRequest
	if err := json.Unmarshal(rawBody, &body); err != nil {
		writeError(writer, http.StatusBadRequest, "INVALID_REQUEST", "请求体不是有效 JSON", false)
		return
	}
	provider, ok := server.providerForModel(body.Model)
	if !ok {
		writeError(writer, http.StatusServiceUnavailable, "NO_PROVIDER", "没有可用的 Provider，请先在 BettRouter 中配置上游", true)
		return
	}
	if provider.Protocol != "openai-chat" {
		writeError(writer, http.StatusNotImplemented, "PROTOCOL_UNSUPPORTED", "当前原型只支持 OpenAI Chat Completions 上游", false)
		return
	}
	wroteResponse, err := forwardOpenAI(writer, request, provider, rawBody)
	if err != nil {
		server.addLog("upstream error: " + sanitizeError(err.Error()))
		if !wroteResponse {
			writeError(writer, http.StatusBadGateway, "UPSTREAM_UNAVAILABLE", "上游 Provider 暂时不可用", true)
		}
	}
}

func (server *gateway) providerForModel(model string) (providerConfig, bool) {
	server.mu.RLock()
	defer server.mu.RUnlock()
	var first providerConfig
	for _, provider := range server.providers {
		if !provider.Enabled {
			continue
		}
		if first.ID == "" {
			first = provider
		}
		if model == provider.Model {
			return provider, true
		}
	}
	return first, first.ID != ""
}

func forwardOpenAI(writer http.ResponseWriter, original *http.Request, provider providerConfig, body []byte) (bool, error) {
	target, err := url.Parse(strings.TrimRight(provider.BaseURL, "/") + "/chat/completions")
	if err != nil {
		return false, err
	}
	upstreamRequest, err := http.NewRequestWithContext(original.Context(), http.MethodPost, target.String(), strings.NewReader(string(body)))
	if err != nil {
		return false, err
	}
	upstreamRequest.Header.Set("Content-Type", "application/json")
	if provider.APIKey != "" {
		upstreamRequest.Header.Set("Authorization", "Bearer "+provider.APIKey)
	}
	client := &http.Client{Timeout: 10 * time.Minute}
	response, err := client.Do(upstreamRequest)
	if err != nil {
		return false, err
	}
	defer response.Body.Close()
	for key, values := range response.Header {
		if strings.EqualFold(key, "Content-Length") || strings.EqualFold(key, "Connection") {
			continue
		}
		for _, value := range values {
			writer.Header().Add(key, value)
		}
	}
	writer.WriteHeader(response.StatusCode)
	_, err = io.Copy(writer, response.Body)
	return true, err
}

func (server *gateway) authorized(request *http.Request) bool {
	return request.Header.Get("X-BettRouter-Token") == server.instance.BootstrapToken
}

func writeJSON(writer http.ResponseWriter, status int, value any) {
	writer.Header().Set("Content-Type", "application/json")
	writer.WriteHeader(status)
	_ = json.NewEncoder(writer).Encode(value)
}

func writeError(writer http.ResponseWriter, status int, code, message string, retryable bool) {
	writeJSON(writer, status, map[string]any{
		"error": map[string]any{
			"code": code, "message": message, "retryable": retryable,
			"requestId": requestID(),
		},
	})
}

func requestID() string {
	bytes := make([]byte, 8)
	if _, err := rand.Read(bytes); err != nil {
		return "local-request"
	}
	return "local-" + hex.EncodeToString(bytes)
}

func sanitizeError(message string) string {
	if len(message) > 240 {
		return message[:240]
	}
	return message
}
