import { FormEvent, useEffect, useMemo, useState } from "react";
import { api } from "./lib/api";
import type {
  Agent,
  AgentId,
  BackupEntry,
  GatewayStatus,
  Protocol,
  Provider,
  ProviderInput,
} from "./types";

const FALLBACK_AGENTS: Agent[] = [
  { id: "claude-code", display_name: "Claude Code", executable_path: null, config_root: null, status: "unknown" },
  { id: "codex", display_name: "Codex", executable_path: null, config_root: null, status: "unknown" },
  { id: "opencode", display_name: "OpenCode", executable_path: null, config_root: null, status: "unknown" },
  { id: "pi", display_name: "Pi", executable_path: null, config_root: null, status: "unknown" },
  { id: "omp", display_name: "Oh My Pi", executable_path: null, config_root: null, status: "unknown" },
];

const EMPTY_FORM: ProviderInput = {
  name: "",
  protocol: "openai-chat",
  base_url: "https://api.openai.com/v1",
  model: "gpt-4.1-mini",
  api_key: "",
  enabled: true,
};

function App() {
  const [agents, setAgents] = useState<Agent[]>(FALLBACK_AGENTS);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [activeAgent, setActiveAgent] = useState<AgentId>("claude-code");
  const [gateway, setGateway] = useState<GatewayStatus>({
    state: "stopped",
    listen_url: null,
    pid: null,
    last_error: null,
  });
  const [form, setForm] = useState<ProviderInput>(EMPTY_FORM);
  const [showForm, setShowForm] = useState(false);
  const [showBackups, setShowBackups] = useState(false);
  const [backups, setBackups] = useState<BackupEntry[]>([]);
  const [notice, setNotice] = useState<string | null>(null);

  const activeAgentInfo = useMemo(
    () => agents.find((agent) => agent.id === activeAgent) ?? FALLBACK_AGENTS[0],
    [activeAgent, agents],
  );

  async function refresh() {
    try {
      const [nextAgents, nextProviders, nextGateway] = await Promise.all([
        api.listAgents(),
        api.listProviders(),
        api.gatewayStatus(),
      ]);
      setAgents(nextAgents);
      setProviders(nextProviders);
      setGateway(nextGateway);
    } catch {
      setNotice("正在使用预览数据。桌面后端启动后会自动连接本地数据库。");
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  async function handleGatewayToggle() {
    try {
      const next = gateway.state === "ready"
        ? await api.stopGateway()
        : await api.startGateway();
      setGateway(next);
      setNotice(next.state === "ready" ? "本地网关已启动" : "本地网关已停止");
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "网关操作失败");
    }
  }

  async function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    try {
      await api.saveProvider(form);
      setForm(EMPTY_FORM);
      setShowForm(false);
      setNotice("Provider 已保存");
      await refresh();
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "Provider 保存失败");
    }
  }

  async function handleSwitch(provider: Provider) {
    try {
      await api.switchProvider(activeAgent, provider.id);
      setNotice(`${activeAgentInfo.display_name} 已切换到 ${provider.name}`);
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "切换失败");
    }
  }

  async function handleExport() {
    try {
      const data = await api.exportData();
      await navigator.clipboard.writeText(data);
      setNotice("已将不含密钥的配置导出 JSON 复制到剪贴板");
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "导出失败");
    }
  }

  async function openBackups() {
    try {
      setBackups(await api.listBackups());
      setShowBackups(true);
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "读取备份失败");
    }
  }

  async function handleRestoreBackup(backup: BackupEntry) {
    try {
      await api.restoreBackup(backup.id);
      setNotice(`已恢复 ${backup.originalPath}，请重新启动对应 Agent`);
      setShowBackups(false);
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "恢复备份失败");
    }
  }

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand-mark"><span className="brand-dot" /> BettRouter</div>
        <div className="sidebar-label">AGENTS</div>
        <nav className="agent-nav" aria-label="Agents">
          {agents.map((agent) => (
            <button
              className={`agent-nav-item ${agent.id === activeAgent ? "selected" : ""}`}
              key={agent.id}
              onClick={() => setActiveAgent(agent.id)}
            >
              <span className="agent-glyph">{agent.display_name.slice(0, 1)}</span>
              <span>{agent.display_name}</span>
              <span className={`agent-status ${agent.status}`} />
            </button>
          ))}
        </nav>
        <div className="sidebar-spacer" />
        <button className="sidebar-link" onClick={handleExport}>导出配置</button>
        <button className="sidebar-link" onClick={() => void openBackups()}>备份恢复</button>
        <button className="sidebar-link">设置</button>
        <div className="sidebar-version">BettRouter 0.1.0 · MVP</div>
      </aside>

      <main className="content-area">
        <header className="page-header">
          <div>
            <div className="eyebrow">AGENT CONFIGURATION</div>
            <h1>{activeAgentInfo.display_name}</h1>
            <p>管理 Provider，并将选中的配置写入 Agent。</p>
          </div>
          <div className="header-actions">
            <span className={`gateway-pill ${gateway.state}`}>
              <span className="status-dot" /> 网关 {gateway.state === "ready" ? "运行中" : "未启动"}
            </span>
            <button className="button button-primary" onClick={() => setShowForm(true)}>+ 添加 Provider</button>
          </div>
        </header>

        {notice && <div className="notice" role="status">{notice}<button onClick={() => setNotice(null)}>×</button></div>}

        <section className="gateway-card">
          <div className="gateway-card-copy">
            <div className="section-kicker">LOCAL GATEWAY</div>
            <h2>统一入口</h2>
            <p>Agent → BettRouter 本地网关 → Provider。首版使用 loopback，默认不开放局域网访问。</p>
          </div>
          <div className="gateway-meta">
            <div><span>地址</span><strong>{gateway.listen_url ?? "127.0.0.1:3425"}</strong></div>
            <div><span>状态</span><strong>{gateway.state === "ready" ? "健康" : "已停止"}</strong></div>
            <button className="button button-secondary" onClick={() => void handleGatewayToggle()}>
              {gateway.state === "ready" ? "停止网关" : "启动网关"}
            </button>
          </div>
        </section>

        <section className="content-section">
          <div className="section-heading">
            <div><h2>Providers</h2><p>{providers.length} 个本地 Provider 配置</p></div>
            <div className="section-tools"><span className="mode-label">当前模式：<b>直连</b></span></div>
          </div>
          {providers.length === 0 ? (
            <div className="empty-state">
              <div className="empty-icon">＋</div>
              <h3>还没有 Provider</h3>
              <p>添加一个 OpenAI、Anthropic 或兼容协议的 Provider 开始使用。</p>
              <button className="button button-secondary" onClick={() => setShowForm(true)}>添加第一个 Provider</button>
            </div>
          ) : (
            <div className="provider-list">
              {providers.map((provider) => (
                <article className="provider-card" key={provider.id}>
                  <div className="provider-icon">{provider.name.slice(0, 1).toUpperCase()}</div>
                  <div className="provider-main">
                    <div className="provider-title-row"><h3>{provider.name}</h3>{provider.enabled && <span className="tag success">已启用</span>}</div>
                    <p>{provider.base_url}</p>
                    <span className="provider-model">{provider.protocol} · {provider.model}</span>
                  </div>
                  <div className="provider-actions">
                    <button className="button button-primary small" onClick={() => void handleSwitch(provider)}>切换</button>
                    <button className="icon-button" aria-label={`编辑 ${provider.name}`} onClick={() => { setForm({ ...provider, api_key: "" }); setShowForm(true); }}>···</button>
                  </div>
                </article>
              ))}
            </div>
          )}
        </section>
      </main>

      {showForm && (
        <div className="modal-backdrop" role="presentation" onMouseDown={() => setShowForm(false)}>
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="provider-dialog-title" onMouseDown={(event) => event.stopPropagation()}>
            <div className="modal-header"><div><div className="section-kicker">PROVIDER</div><h2 id="provider-dialog-title">添加 Provider</h2></div><button className="icon-button" onClick={() => setShowForm(false)} aria-label="关闭">×</button></div>
            <form onSubmit={(event) => void handleSave(event)}>
              <label>名称<input required value={form.name} onChange={(event) => setForm({ ...form, name: event.target.value })} placeholder="例如：OpenAI 主账号" /></label>
              <label>协议<select value={form.protocol} onChange={(event) => setForm({ ...form, protocol: event.target.value as Protocol })}><option value="openai-chat">OpenAI Chat Completions</option><option value="openai-responses">OpenAI Responses</option><option value="anthropic-messages">Anthropic Messages</option><option value="gemini">Gemini</option></select></label>
              <label>Base URL<input required type="url" value={form.base_url} onChange={(event) => setForm({ ...form, base_url: event.target.value })} /></label>
              <label>模型<input required value={form.model} onChange={(event) => setForm({ ...form, model: event.target.value })} /></label>
              <label>API Key<input type="password" value={form.api_key ?? ""} onChange={(event) => setForm({ ...form, api_key: event.target.value })} placeholder="保存在系统凭据库，不写入 SQLite" /></label>
              <div className="modal-footer"><button type="button" className="button button-secondary" onClick={() => setShowForm(false)}>取消</button><button type="submit" className="button button-primary">保存 Provider</button></div>
            </form>
          </div>
        </div>
      )}

      {showBackups && (
        <div className="modal-backdrop" role="presentation" onMouseDown={() => setShowBackups(false)}>
          <div className="modal backup-modal" role="dialog" aria-modal="true" aria-labelledby="backup-dialog-title" onMouseDown={(event) => event.stopPropagation()}>
            <div className="modal-header"><div><div className="section-kicker">RECOVERY</div><h2 id="backup-dialog-title">配置备份恢复</h2></div><button className="icon-button" onClick={() => setShowBackups(false)} aria-label="关闭">×</button></div>
            {backups.length === 0 ? (
              <div className="backup-empty">还没有 Agent 配置备份。每次切换 Provider 前会自动创建备份。</div>
            ) : (
              <div className="backup-list">
                {backups.map((backup) => (
                  <div className="backup-row" key={backup.id}>
                    <div><strong>{backup.agentId}</strong><span>{backup.originalPath}</span><small>{new Date(backup.createdAt * 1000).toLocaleString()}</small></div>
                    <button className="button button-secondary small" onClick={() => void handleRestoreBackup(backup)}>恢复</button>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
