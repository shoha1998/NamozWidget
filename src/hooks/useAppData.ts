import { useCallback, useEffect, useState } from "react";
import { api, events } from "../services/api";
import type { Settings, Snapshot, Status } from "../types";

/** Settings, prayer snapshot and status, kept in sync with backend events. */
export function useAppData() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [status, setStatus] = useState<Status>({ loading: true, offline: false, lastError: null });

  useEffect(() => {
    const unlisten = [events.onSnapshot(setSnapshot), events.onStatus(setStatus), events.onSettings(setSettings)];
    // Subscribe first, then fetch, so no update is missed in between.
    Promise.all([api.getSettings(), api.getSnapshot(), api.getStatus()])
      .then(([s, snap, st]) => {
        setSettings(s);
        if (snap) setSnapshot(snap);
        setStatus(st);
      })
      .catch((e) => console.error("initial load failed", e));
    return () => {
      unlisten.forEach((p) => p.then((f) => f()));
    };
  }, []);

  const refresh = useCallback(() => {
    api.refreshNow().catch(() => undefined);
  }, []);

  return { settings, setSettings, snapshot, status, refresh };
}
