import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorText } from "../api";
import type { RouterStatus } from "../ai";

/** Follows the AI gateway while the assistant is open. `version` changes when AI settings are saved. */
export function useRouterStatus(version: number) {
  const [router, setRouter] = useState<RouterStatus | null>(null);
  const [baseUrl, setBaseUrl] = useState("");
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const refresh = useCallback(async () => {
    try { const status = await api.aiRouterStatus(); if (mounted.current) setRouter(status); return status; }
    catch { return null; /* Keep the last known status. */ }
  }, []);
  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    api.aiSettings().then(settings => { if (active) setBaseUrl(settings.base_url); }).catch(() => { /* The assistant reports it. */ });
    const poll = async () => {
      const status = document.hidden ? null : await refresh();
      if (active) timer = setTimeout(() => void poll(), status?.starting ? 1500 : 10_000);
    };
    void poll();
    return () => { active = false; clearTimeout(timer); };
  }, [version, refresh]);
  const start = async () => {
    setRouter(before => before && { ...before, starting: true, error: null });
    try { const status = await api.startAiRouter(baseUrl); if (mounted.current) setRouter(status); }
    catch (error) { if (mounted.current) setRouter(before => before && { ...before, starting: false, error: errorText(error) }); }
  };
  return { router, local: /^http:\/\/(localhost|127\.0\.0\.1)[:/]/.test(baseUrl), refresh, start };
}

/** One line saying whether 9router (or a remote gateway) is up, with a way to start it when it is not. */
export function RouterBadge({ router, local, onStart }: { router: RouterStatus | null; local: boolean; onStart(): Promise<void> }) {
  if (!router) return null;
  const [state, label] = router.running ? ["running", local ? "9router running" : "Gateway connected"]
    : router.starting ? ["starting", router.installed ? "Starting 9router…" : "Installing 9router…"]
    : !local ? ["stopped", "Gateway offline"]
    : router.error ? ["failed", "9router failed"]
    : ["stopped", "9router stopped"];
  return <div className="router-badge" data-state={state} title={state === "failed" ? router.error ?? undefined : router.base_url ?? undefined}>
    {state === "starting" ? <span className="spinner" aria-hidden /> : <span className="router-dot" aria-hidden />}
    <span role="status">{label}</span>
    {local && (state === "stopped" || state === "failed") && <button type="button" className="text-button" aria-label="Start 9router" onClick={() => void onStart()}>{state === "failed" ? "Retry" : "Start"}</button>}
  </div>;
}
