import { useEffect, useRef, useState } from "react";
import { useI18n } from "../i18n";
import { api } from "../services/api";
import type { Location } from "../types";

export function CitySearch({ onPick }: { onPick: (l: Location) => void }) {
  const { t, lang } = useI18n();
  const [q, setQ] = useState("");
  const [results, setResults] = useState<Location[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const seq = useRef(0);

  useEffect(() => {
    const query = q.trim();
    if (query.length < 2) {
      setResults([]);
      setError(null);
      return;
    }
    const id = ++seq.current;
    const timer = window.setTimeout(async () => {
      setBusy(true);
      try {
        const r = await api.searchCity(query, lang);
        if (id === seq.current) {
          setResults(r);
          setError(null);
        }
      } catch {
        if (id === seq.current) setError(t("err.network"));
      } finally {
        if (id === seq.current) setBusy(false);
      }
    }, 400);
    return () => window.clearTimeout(timer);
  }, [q, lang, t]);

  return (
    <div className="city-search">
      <input type="search" value={q} placeholder={t("searchCity")} onChange={(e) => setQ(e.target.value)} spellCheck={false} />
      {(busy || error || results.length > 0 || q.trim().length >= 2) && (
        <ul className="results">
          {busy && <li className="muted">{t("searching")}</li>}
          {!busy && error && <li className="muted">{error}</li>}
          {!busy && !error && results.length === 0 && <li className="muted">{t("noResults")}</li>}
          {!busy &&
            results.map((r) => (
              <li key={`${r.latitude},${r.longitude}`}>
                <button
                  onClick={() => {
                    onPick(r);
                    setQ("");
                    setResults([]);
                  }}
                >
                  <span className="r-name">{r.name}</span>
                  <span className="r-country">{r.country}</span>
                </button>
              </li>
            ))}
        </ul>
      )}
    </div>
  );
}
