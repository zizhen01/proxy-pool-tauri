export type ProxyRecord = {
  proxy: string;
  https: boolean;
  source: string;
  source_tier: string;
  score: number;
  fail_count: number;
  last_time: string;
};

export type CountInfo = {
  total: number;
  https: number;
};

export type LeaseStats = {
  total: number;
  available: number;
  cooling: number;
  leased: number;
  avg_score: number;
  events_5m: number;
  success_rate_5m: number;
  ban_rate_5m: number;
  cooling_targets: number;
};

export type ApiKeyInfo = {
  id: string;
  name: string;
  key_prefix: string;
  enabled: boolean;
  created_at: number;
  rate_limit_per_minute: number;
  bound_client_id: string;
};

export type CreatedApiKey = {
  id: string;
  name: string;
  api_key: string;
  rate_limit_per_minute: number;
  bound_client_id: string;
};

export type LeaseInfo = {
  lease_id: string;
  proxy: string;
  lease_until: number;
  client_id: string;
  target_host: string;
  require_https: boolean;
  sticky_hit: boolean;
};

export type LeaseAndTestResult = {
  lease: LeaseInfo | null;
  tested_url: string;
  result: string;
  success: boolean;
  latency_ms: number;
  status_code: number | null;
  error: string | null;
  reported: boolean;
};

export type LeaseGatewayInfo = {
  lease: LeaseInfo;
  local_host: string;
  local_port: number;
  proxy_url: string;
};

export type ActiveGatewayInfo = {
  lease_id: string;
  client_id: string;
  target_host: string;
  lease_until: number;
  local_host: string;
  local_port: number;
  proxy_url: string;
  upstream_proxy: string;
};

export type RiskyProxy = {
  proxy: string;
  source_tier: string;
  fail_count: number;
  fail_streak: number;
  score: number;
  avg_latency_ms: number;
  leased_by: string;
  last_checked: string;
};

export type AdminDashboard = {
  total: number;
  https_count: number;
  paid_count: number;
  free_count: number;
  leased_count: number;
  cooling_count: number;
  avg_latency_ms: number;
  total_keys: number;
  enabled_keys: number;
  disabled_keys: number;
  events_5m: Record<string, number>;
  risky_proxies: RiskyProxy[];
};

export type AppData = {
  rows: ProxyRecord[];
  count: CountInfo;
  leaseStats: LeaseStats | null;
  apiKeys: ApiKeyInfo[];
  adminDashboard: AdminDashboard | null;
  logs: AppLogEntry[];
  gateways: ActiveGatewayInfo[];
};

export type OverviewPageProps = {
  count: CountInfo;
  leaseStats: LeaseStats | null;
  adminDashboard: AdminDashboard | null;
  eventsChartData: Array<{ name: string; value: number }>;
  sourceTierPie: Array<{ name: string; value: number }>;
  httpsRatio: string;
};

export type PoolPageProps = {
  rows: ProxyRecord[];
  query: string;
  setQuery: (v: string) => void;
  checkBusy: boolean;
  runFetch: () => Promise<void>;
  runResetAll: () => Promise<void>;
  runCheck: () => Promise<void>;
  remove: (proxy: string) => Promise<void>;
};

export type LeaseLabPageProps = {
  leaseClientId: string;
  setLeaseClientId: (v: string) => void;
  leaseTargetHost: string;
  setLeaseTargetHost: (v: string) => void;
  leaseTtl: string;
  setLeaseTtl: (v: string) => void;
  leasePreferredPort: string;
  setLeasePreferredPort: (v: string) => void;
  leaseRequireHttps: boolean;
  setLeaseRequireHttps: (v: boolean) => void;
  leaseResult: string;
  setLeaseResult: (v: string) => void;
  leaseLatency: string;
  setLeaseLatency: (v: string) => void;
  leaseInfo: LeaseInfo | null;
  leaseGateway: LeaseGatewayInfo | null;
  activeGateways: ActiveGatewayInfo[];
  busy: boolean;
  leaseTestBusy: boolean;
  runLease: () => Promise<void>;
  runReport: () => Promise<void>;
  runRelease: () => Promise<void>;
  releaseLeaseById: (leaseId: string, clientId: string) => Promise<void>;
  runLeaseAndTest: () => Promise<void>;
  leaseTestResult: LeaseAndTestResult | null;
  preview: ProxyRecord | null;
  runGetSample: (pop: boolean) => Promise<void>;
  apiKeys: ApiKeyInfo[];
  keyName: string;
  setKeyName: (v: string) => void;
  keyRate: string;
  setKeyRate: (v: string) => void;
  keyBoundClient: string;
  setKeyBoundClient: (v: string) => void;
  createKey: () => Promise<void>;
  createdKey: CreatedApiKey | null;
  revokeKey: (id: string) => Promise<void>;
};

export type ReportEventLog = {
  id: number;
  target_host: string;
  result: string;
  created_at: number;
};

export type AppLogEntry = {
  id: number;
  category: string;
  message: string;
  created_at: number;
};

export type LogPageProps = {
  logs: AppLogEntry[];
  busy: boolean;
};

export type ValidatePageProps = {
  busy: boolean;
  targetsText: string;
  setTargetsText: (v: string) => void;
  saveTargets: () => Promise<void>;
  resetTargetsText: () => void;
};
