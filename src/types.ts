export type AgentId = "claude-code" | "codex" | "opencode" | "pi" | "omp";

export type Protocol =
  | "openai-chat"
  | "openai-responses"
  | "anthropic-messages"
  | "gemini";

export interface Agent {
  id: AgentId;
  display_name: string;
  executable_path: string | null;
  config_root: string | null;
  status: "installed" | "missing" | "unreadable" | "unknown";
}

export interface Provider {
  id: string;
  name: string;
  protocol: Protocol;
  base_url: string;
  model: string;
  enabled: boolean;
  secret_ref?: string | null;
  sort_order: number;
  created_at: number;
  updated_at: number;
}

export interface ProviderInput {
  id?: string;
  name: string;
  protocol: Protocol;
  base_url: string;
  model: string;
  api_key?: string;
  enabled: boolean;
}

export interface GatewayStatus {
  state: "stopped" | "starting" | "ready" | "stopping" | "failed";
  listen_url: string | null;
  pid: number | null;
  last_error: string | null;
}

export interface BackupEntry {
  id: string;
  agentId: string;
  originalPath: string;
  backupPath: string;
  createdAt: number;
  existedBefore: boolean;
}
