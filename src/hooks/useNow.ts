import { useEffect, useState } from "react";

/** Current time, updated on every wall-clock second boundary. */
export function useNow(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    let timer: number;
    const tick = () => {
      const n = Date.now();
      setNow(n);
      timer = window.setTimeout(tick, 1000 - (n % 1000) + 5);
    };
    tick();
    // After sleep/resume or when the widget is shown again, update at once.
    const wake = () => setNow(Date.now());
    document.addEventListener("visibilitychange", wake);
    window.addEventListener("focus", wake);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", wake);
      window.removeEventListener("focus", wake);
    };
  }, []);
  return now;
}
