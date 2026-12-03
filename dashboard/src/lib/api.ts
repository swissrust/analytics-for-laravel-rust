import { useCallback, useEffect, useState } from "react"

export type Totals = {
  visitors: number
  visits: number
  pageviews: number
  events: number
  bounce_rate: number
  visit_seconds: number
  views_per_visit: number
}

export type Row = { name: string; visitors: number; visits: number; pageviews: number; bounce_rate: number }
export type Page = {
  path: string
  visitors: number
  pageviews: number
  entries: number
  exits: number
  seconds: number | null
}
export type Reached = { name: string; count: number; visitors: number; conversion_rate: number }
export type Funnel = {
  name: string
  steps: { step: string; visitors: number; rate: number; overall_rate: number }[]
}
export type Rating = "good" | "needs improvement" | "poor"
export type Vital = {
  name: "LCP" | "INP" | "CLS" | "FCP" | "TTFB"
  samples: number
  p50: number
  p75: number
  p95: number
  good: number
  needs_improvement: number
  poor: number
  rating: Rating
}
export type Group = {
  name: string
  samples: number
  lcp_ms: number | null
  inp_ms: number | null
  cls: number | null
  ttfb_ms: number | null
  rating: Rating | null
}
export type Speed = {
  samples: number
  vitals: Vital[]
  loading: {
    dns_ms: number | null
    connect_ms: number | null
    ttfb_ms: number | null
    dom_ms: number | null
    load_ms: number | null
  } | null
  page_changes: { samples: number; p50_ms: number; p75_ms: number; p95_ms: number } | null
  series: { at: string; samples: number; lcp_ms: number | null; inp_ms: number | null; cls: number | null }[]
  pages: (Omit<Group, "name"> & { path: string })[]
  devices: Group[]
  browsers: Group[]
  countries: Group[]
  connections: Group[]
}
export type ScriptError = {
  message: string
  source: string
  count: number
  visitors: number
  browsers: string[]
  pages: string[]
}
export type Report = {
  period: { name: string; from: string; to: string; bucket: "hour" | "day" | "month" }
  totals: Totals
  previous: Totals | null
  series: { at: string; visitors: number; visits: number; pageviews: number }[]
  pages: Page[]
  sources: Row[]
  channels: Row[]
  campaigns: Row[]
  countries: Row[]
  languages: Row[]
  browsers: Row[]
  systems: Row[]
  devices: Row[]
  screens: Row[]
  events: Reached[]
  goals: Reached[]
  funnels: Funnel[]
  not_found: { name: string; count: number }[]
  speed: Speed | null
  errors: ScriptError[]
}

export type Filter = Record<string, string>

const REFRESH_EVERY = 60_000

/** Reads the report and the number of visitors on the site, and reads them again every minute. */
export function useReport(period: string, filter: Filter, token: string, onDenied: () => void) {
  const [report, setReport] = useState<Report | null>(null)
  const [live, setLive] = useState<number | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const asked = JSON.stringify(filter)

  const load = useCallback(async () => {
    const query = new URLSearchParams({ period, ...JSON.parse(asked) })
    const headers: HeadersInit = token ? { authorization: `Bearer ${token}` } : {}
    try {
      const [stats, now] = await Promise.all([
        fetch(`/_analytics/api/stats?${query}`, { headers }),
        fetch("/_analytics/api/live", { headers }),
      ])
      if (stats.status === 404) {
        onDenied()
        return
      }
      if (!stats.ok) throw new Error(`The report couldn't be read (${stats.status}).`)
      setReport(await stats.json())
      setLive(now.ok ? (await now.json()).visitors : null)
      setError(null)
    } catch (problem) {
      setError(problem instanceof Error ? problem.message : "The report couldn't be read.")
    } finally {
      setLoading(false)
    }
    // `onDenied` is a new function on every render; the report doesn't depend on it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [period, asked, token])

  useEffect(() => {
    // Reading from the server is what this effect is for; its answer is the state.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    load()
    const timer = setInterval(load, REFRESH_EVERY)
    return () => clearInterval(timer)
  }, [load])

  return { report, live, error, loading }
}
