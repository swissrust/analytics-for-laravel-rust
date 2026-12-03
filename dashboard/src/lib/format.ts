const whole = new Intl.NumberFormat("en")
const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 })

/** A count: every digit up to ten thousand, shortened above. */
export function count(value: number): string {
  return value >= 10_000 ? compact.format(value) : whole.format(value)
}

/** Seconds as `1m 32s`. */
export function duration(seconds: number): string {
  const rounded = Math.round(seconds)
  return rounded >= 60 ? `${Math.floor(rounded / 60)}m ${String(rounded % 60).padStart(2, "0")}s` : `${rounded}s`
}

/** Milliseconds as `254 ms` or `2.80 s`. */
export function milliseconds(value: number | null): string {
  if (value == null) return "–"
  return value >= 1000 ? `${(value / 1000).toFixed(2)} s` : `${Math.round(value)} ms`
}

/** A layout shift, which has no unit. */
export function shift(value: number | null): string {
  return value == null ? "–" : value.toFixed(2)
}

export function percent(value: number): string {
  return `${value}%`
}

/** The change from one number to another, in whole percent. `null` when there was nothing before. */
export function change(now: number, before: number | undefined): number | null {
  return before ? Math.round(((now - before) / before) * 100) : null
}

/** A step of the chart as its axis shows it: the hour of a day, the day of a month, or the month. */
export function step(at: string): string {
  if (at.length > 10) return at.slice(11)
  if (at.length > 7) return at.slice(5)
  return at
}
