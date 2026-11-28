import { pad2, zonedParts } from "../lib/time";

export function Clock({ now, timeZone, format }: { now: number; timeZone: string; format: "24h" | "12h" }) {
  const p = zonedParts(now, timeZone);
  let hour = p.hour;
  let suffix = "";
  if (format === "12h") {
    suffix = hour < 12 ? "AM" : "PM";
    hour = hour % 12 === 0 ? 12 : hour % 12;
  }
  return (
    <div className="clock" aria-live="off">
      <span className="hm">
        {format === "12h" ? hour : pad2(hour)}
        <span className="colon">:</span>
        {pad2(p.minute)}
      </span>
      <span className="side">
        <span className="sec">{pad2(p.second)}</span>
        {suffix && <span className="ampm">{suffix}</span>}
      </span>
    </div>
  );
}
