import { invoke } from "@tauri-apps/api/core";
import type {
  Agent,
  AgentId,
  BackupEntry,
  GatewayStatus,
  Provider,
  ProviderInput,
} from "../types";

export const api = {
  listAgents: () => invoke<Agent[]>("list_agents"),
  listProviders: () => invoke<Provider[]>("list_providers"),
  saveProvider: (provider: ProviderInput) =>
    invoke<Provider>("save_provider", { provider }),
  deleteProvider: (id: string) => invoke<void>("delete_provider", { id }),
  switchProvider: (agentId: AgentId, providerId: string) =>
    invoke<void>("switch_provider", { agentId, providerId }),
  exportData: () => invoke<string>("export_data"),
  listBackups: () => invoke<BackupEntry[]>("list_backups"),
  restoreBackup: (id: string) => invoke<BackupEntry>("restore_backup", { id }),
  gatewayStatus: () => invoke<GatewayStatus>("gateway_status"),
  startGateway: () => invoke<GatewayStatus>("start_gateway"),
  stopGateway: () => invoke<GatewayStatus>("stop_gateway"),
};
