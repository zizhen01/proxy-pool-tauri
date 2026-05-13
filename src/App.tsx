import { invoke } from "@tauri-apps/api/core";
import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState, useTransition } from "react";
import { HashRouter } from "react-router-dom";

import {
  ConductorAppNameBar,
  ConductorCanvas,
  ConductorHeaderBar,
  ConductorLayout,
  ConductorMainContent,
  ConductorMainPanel,
  ConductorSidebarBody,
  ConductorSidebarPanel,
} from "conductor-ui";
import { AppRoutes } from "./app/AppRoutes";
import { AppSidebar } from "./app/AppSidebar";
import { useTauriWindowFocus } from "./hooks/useTauriWindowFocus";
import {
  ActiveGatewayInfo,
  AdminDashboard,
  ApiKeyInfo,
  AppData,
  CountInfo,
  CreatedApiKey,
  AppLogEntry,
  LeaseInfo,
  LeaseLabPageProps,
  LeaseAndTestResult,
  LeaseGatewayInfo,
  LogPageProps,
  LeaseStats,
  OverviewPageProps,
  PoolPageProps,
  ProxyRecord,
  ValidatePageProps,
} from "./types/dashboard";

function App() {
  const isFocused = useTauriWindowFocus(true);

  const [data, setData] = useState<AppData>({
    rows: [],
    count: { total: 0, https: 0 },
    leaseStats: null,
    apiKeys: [],
    adminDashboard: null,
    logs: [],
    gateways: [],
  });

  const [preview, setPreview] = useState<ProxyRecord | null>(null);
  const [createdKey, setCreatedKey] = useState<CreatedApiKey | null>(null);

  const [query, setQuery] = useState("");
  const [keyName, setKeyName] = useState("panel-user");
  const [keyRate, setKeyRate] = useState("120");
  const [keyBoundClient, setKeyBoundClient] = useState("");

  const [leaseClientId, setLeaseClientId] = useState("client-1");
  const [leaseTargetHost, setLeaseTargetHost] = useState("example.com");
  const [leaseTtl, setLeaseTtl] = useState("60");
  const [leasePreferredPort, setLeasePreferredPort] = useState("");
  const [leaseRequireHttps, setLeaseRequireHttps] = useState(false);
  const [leaseResult, setLeaseResult] = useState("success");
  const [leaseLatency, setLeaseLatency] = useState("120");
  const [leaseInfo, setLeaseInfo] = useState<LeaseInfo | null>(null);
  const [leaseGateway, setLeaseGateway] = useState<LeaseGatewayInfo | null>(null);
  const [leaseTestResult, setLeaseTestResult] = useState<LeaseAndTestResult | null>(null);
  const [leaseTestBusy, setLeaseTestBusy] = useState(false);
  const [checkBusy, setCheckBusy] = useState(false);

  const [busy, setBusy] = useState(false);
  const [fetchSchedulerOn, setFetchSchedulerOn] = useState(false);
  const [checkSchedulerOn, setCheckSchedulerOn] = useState(false);
  const [validationTargets, setValidationTargets] = useState<string[]>([]);
  const [targetsText, setTargetsText] = useState("");
  const targetsDirtyRef = useRef(false);
  const [, setError] = useState("");
  const [, startTransition] = useTransition();

  const refresh = useCallback(async (useBusy = true) => {
    if (useBusy) {
      setBusy(true);
    }
    setError("");
    try {
      const [rows, count, leaseStats, adminDashboard, gateways] = await Promise.all([
        invoke<ProxyRecord[]>("get_all", { requireHttps: false }),
        invoke<CountInfo>("count"),
        invoke<LeaseStats>("lease_stats"),
        invoke<AdminDashboard>("admin_dashboard"),
        invoke<ActiveGatewayInfo[]>("list_active_gateways"),
      ]);
      startTransition(() => {
        setData((prev) => ({ ...prev, rows, count, leaseStats, adminDashboard, gateways }));
      });

      void Promise.all([
        invoke<ApiKeyInfo[]>("list_api_keys"),
        invoke<AppLogEntry[]>("list_app_logs", { limit: 0 }),
        invoke<string[]>("list_validation_targets"),
      ])
        .then(([apiKeys, logs, fetchedTargets]) => {
          startTransition(() => {
            setData((prev) => ({ ...prev, apiKeys, logs }));
            setValidationTargets(fetchedTargets);
            if (!targetsDirtyRef.current) {
              setTargetsText(fetchedTargets.join("\n"));
            }
          });
        })
        .catch((e) => {
          setError(String(e));
        });
    } catch (e) {
      setError(String(e));
    } finally {
      if (useBusy) {
        setBusy(false);
      }
    }
  }, []);

  useEffect(() => {
    void refresh(true);
  }, [refresh]);

  const deferredQuery = useDeferredValue(query);
  const filteredRows = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    if (!q) {
      return data.rows;
    }
    return data.rows.filter((item) => {
      return (
        item.proxy.toLowerCase().includes(q) ||
        item.source.toLowerCase().includes(q) ||
        item.source_tier.toLowerCase().includes(q)
      );
    });
  }, [deferredQuery, data.rows]);

  const httpsRatio = useMemo(() => {
    if (data.count.total <= 0) {
      return "0%";
    }
    return `${Math.round((data.count.https / data.count.total) * 100)}%`;
  }, [data.count]);

  const eventsChartData = useMemo(() => {
    const map = data.adminDashboard?.events_5m ?? {};
    return Object.entries(map).map(([name, value]) => ({ name, value }));
  }, [data.adminDashboard]);

  const sourceTierPie = useMemo(() => {
    if (!data.adminDashboard) {
      return [];
    }
    return [
      { name: "free", value: data.adminDashboard.free_count },
      { name: "paid", value: data.adminDashboard.paid_count },
    ];
  }, [data.adminDashboard]);

  async function wrapAction(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  function runFetch() {
    return wrapAction(async () => {
      await invoke<number>("fetch_once");
      await refresh(false);
    });
  }

  function runCheck() {
    setCheckBusy(true);
    setError("");
    return invoke<number>("check_once")
      .then(async () => {
        await refresh(false);
      })
      .catch((e) => {
        setError(String(e));
      })
      .finally(() => {
        setCheckBusy(false);
      });
  }

  function runResetAll() {
    return wrapAction(async () => {
      await invoke<number>("delete_all_proxies");
      await refresh(false);
    });
  }

  function runGetSample(pop: boolean) {
    return wrapAction(async () => {
      const cmd = pop ? "pop_proxy" : "get_proxy";
      const record = await invoke<ProxyRecord | null>(cmd, { requireHttps: false });
      setPreview(record);
      await refresh(false);
    });
  }

  function remove(proxy: string) {
    return wrapAction(async () => {
      await invoke<boolean>("delete_proxy", { proxy });
      await refresh(false);
    });
  }

  function toggleFetchScheduler() {
    return wrapAction(async () => {
      if (!fetchSchedulerOn) {
        const started = await invoke<boolean>("start_fetch_scheduler");
        setFetchSchedulerOn(started || fetchSchedulerOn);
      } else {
        await invoke<boolean>("stop_fetch_scheduler");
        setFetchSchedulerOn(false);
      }
    });
  }

  function toggleCheckScheduler() {
    return wrapAction(async () => {
      if (!checkSchedulerOn) {
        const started = await invoke<boolean>("start_check_scheduler");
        setCheckSchedulerOn(started || checkSchedulerOn);
      } else {
        await invoke<boolean>("stop_check_scheduler");
        setCheckSchedulerOn(false);
      }
    });
  }

  function createKey() {
    return wrapAction(async () => {
      const created = await invoke<CreatedApiKey>("create_api_key", {
        name: keyName,
        rateLimitPerMinute: Number(keyRate) || 0,
        boundClientId: keyBoundClient || null,
      });
      setCreatedKey(created);
      await refresh(false);
    });
  }

  function revokeKey(id: string) {
    return wrapAction(async () => {
      await invoke<boolean>("revoke_api_key", { keyId: id });
      await refresh(false);
    });
  }

  function runLease() {
    return wrapAction(async () => {
      const gateway = await invoke<LeaseGatewayInfo | null>("create_lease_gateway", {
        clientId: leaseClientId,
        targetHost: leaseTargetHost,
        requireHttps: leaseRequireHttps,
        leaseTtlSec: Number(leaseTtl) || 60,
        preferredPort: leasePreferredPort ? Number(leasePreferredPort) : null,
      });
      setLeaseGateway(gateway);
      setLeaseInfo(gateway?.lease ?? null);
      await refresh(false);
    });
  }

  function runReport() {
    return wrapAction(async () => {
      if (!leaseInfo?.lease_id) {
        throw new Error("No lease id available for report");
      }
      await invoke<boolean>("report_lease", {
        leaseId: leaseInfo.lease_id,
        clientId: leaseClientId,
        result: leaseResult,
        latencyMs: Number(leaseLatency) || 0,
      });
      await refresh(false);
    });
  }

  function runRelease() {
    return wrapAction(async () => {
      if (!leaseInfo?.lease_id) {
        throw new Error("No lease id available for release");
      }
      await invoke<boolean>("release_lease", {
        leaseId: leaseInfo.lease_id,
        clientId: leaseClientId,
      });
      setLeaseInfo(null);
      setLeaseGateway(null);
      await refresh(false);
    });
  }

  function releaseLeaseById(leaseId: string, clientId: string) {
    return wrapAction(async () => {
      await invoke<boolean>("release_lease", {
        leaseId,
        clientId,
      });
      if (leaseInfo?.lease_id === leaseId) {
        setLeaseInfo(null);
        setLeaseGateway(null);
      }
      await refresh(false);
    });
  }

  function runLeaseAndTest() {
    setLeaseTestBusy(true);
    setError("");
    return invoke<LeaseAndTestResult | null>("lease_and_test", {
      clientId: leaseClientId,
      targetHost: leaseTargetHost,
      requireHttps: leaseRequireHttps,
      leaseTtlSec: Number(leaseTtl) || 60,
      autoReport: true,
    })
      .then(async (result) => {
        setLeaseTestResult(result);
        setLeaseInfo(result?.lease ?? null);
        if (result?.lease?.lease_id && leaseGateway?.lease.lease_id !== result.lease.lease_id) {
          setLeaseGateway(null);
        }
        await refresh(false);
      })
      .catch((e) => {
        setError(String(e));
      })
      .finally(() => {
        setLeaseTestBusy(false);
      });
  }

  const overviewProps: OverviewPageProps = {
    count: data.count,
    leaseStats: data.leaseStats,
    adminDashboard: data.adminDashboard,
    eventsChartData,
    sourceTierPie,
    httpsRatio,
  };

  const poolProps: PoolPageProps = {
    rows: filteredRows,
    query,
    setQuery,
    checkBusy,
    runFetch,
    runResetAll,
    runCheck,
    remove,
  };

  const leaseLabProps: LeaseLabPageProps = {
    leaseClientId,
    setLeaseClientId,
    leaseTargetHost,
    setLeaseTargetHost,
    leaseTtl,
    setLeaseTtl,
    leasePreferredPort,
    setLeasePreferredPort,
    leaseRequireHttps,
    setLeaseRequireHttps,
    leaseResult,
    setLeaseResult,
    leaseLatency,
    setLeaseLatency,
    leaseInfo,
    leaseGateway,
    activeGateways: data.gateways,
    busy,
    leaseTestBusy,
    runLease,
    runReport,
    runRelease,
    releaseLeaseById,
    runLeaseAndTest,
    leaseTestResult,
    preview,
    runGetSample,
    apiKeys: data.apiKeys,
    keyName,
    setKeyName,
    keyRate,
    setKeyRate,
    keyBoundClient,
    setKeyBoundClient,
    createKey,
    createdKey,
    revokeKey,
  };

  const logProps: LogPageProps = {
    logs: data.logs,
    busy,
  };

  function handleTargetsText(next: string) {
    setTargetsText(next);
    targetsDirtyRef.current = true;
  }

  function resetTargetsText() {
    setTargetsText(validationTargets.join("\n"));
    targetsDirtyRef.current = false;
  }

  function saveTargets() {
    return wrapAction(async () => {
      const targets = targetsText
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean);
      await invoke<number>("replace_validation_targets", { targets });
      setValidationTargets(targets);
      setTargetsText(targets.join("\n"));
      targetsDirtyRef.current = false;
      await refresh(false);
    });
  }

  const validateProps: ValidatePageProps = {
    busy,
    targetsText,
    setTargetsText: handleTargetsText,
    saveTargets,
    resetTargetsText,
  };

  function handleToggleFetchScheduler() {
    void toggleFetchScheduler();
  }

  function handleToggleCheckScheduler() {
    void toggleCheckScheduler();
  }

  return (
    <HashRouter>
      <ConductorLayout>
        <ConductorSidebarPanel isFocused={isFocused}>
          <ConductorAppNameBar isFocused={isFocused}>ProxyPool</ConductorAppNameBar>
          <ConductorSidebarBody>
            <AppSidebar
              fetchSchedulerOn={fetchSchedulerOn}
              checkSchedulerOn={checkSchedulerOn}
              onToggleFetchScheduler={handleToggleFetchScheduler}
              onToggleCheckScheduler={handleToggleCheckScheduler}
            />
          </ConductorSidebarBody>
        </ConductorSidebarPanel>
        <ConductorMainPanel>
          <ConductorHeaderBar isFocused={isFocused} />
          <ConductorCanvas>
            <ConductorMainContent>
              <AppRoutes
                overviewProps={overviewProps}
                poolProps={poolProps}
                leaseLabProps={leaseLabProps}
                logProps={logProps}
                validateProps={validateProps}
              />
            </ConductorMainContent>
          </ConductorCanvas>
        </ConductorMainPanel>
      </ConductorLayout>
    </HashRouter>
  );
}

export default App;
