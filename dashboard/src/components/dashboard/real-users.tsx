import { useState } from "react"

import { Breakdown, type Column, Rows } from "@/components/dashboard/breakdown"
import { TrendChart } from "@/components/dashboard/trend-chart"
import { Badge } from "@/components/ui/badge"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@/components/ui/empty"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { Group, Rating, ScriptError, Speed, Vital } from "@/lib/api"
import { count, milliseconds, shift } from "@/lib/format"
import { cn } from "@/lib/utils"

const VITALS: Record<Vital["name"], { title: string; hint: string; format: (value: number | null) => string }> = {
  LCP: { title: "Largest paint", hint: "When the main content was visible", format: milliseconds },
  INP: { title: "Reaction", hint: "How long the page took to react", format: milliseconds },
  CLS: { title: "Layout shift", hint: "How much the page jumped around", format: shift },
  FCP: { title: "First paint", hint: "When anything was visible", format: milliseconds },
  TTFB: { title: "First byte", hint: "How long network and server took", format: milliseconds },
}

const RATINGS: Record<Rating, { words: string; dot: string }> = {
  good: { words: "Good", dot: "bg-good" },
  "needs improvement": { words: "Needs improvement", dot: "bg-fair" },
  poor: { words: "Poor", dot: "bg-poor" },
}

function Rated({ rating }: { rating: Rating | null }) {
  if (!rating) return <span className="text-muted-foreground">–</span>

  return (
    <Badge variant="outline">
      <span className={cn("size-2 rounded-full", RATINGS[rating].dot)} />
      {RATINGS[rating].words}
    </Badge>
  )
}

function VitalCard({ vital }: { vital: Vital }) {
  const { title, hint, format } = VITALS[vital.name]
  const shares = [
    { key: "good", share: vital.good, bar: "bg-good" },
    { key: "fair", share: vital.needs_improvement, bar: "bg-fair" },
    { key: "poor", share: vital.poor, bar: "bg-poor" },
  ]

  return (
    <Card>
      <CardHeader>
        <CardDescription>
          {title} · {vital.name}
        </CardDescription>
        <CardTitle className="text-2xl font-semibold whitespace-nowrap tabular-nums">{format(vital.p75)}</CardTitle>
      </CardHeader>
      <CardContent className="flex flex-col gap-2">
        <Rated rating={vital.rating} />
        <div
          className="flex h-2 gap-0.5"
          role="img"
          aria-label={`${vital.good}% good, ${vital.needs_improvement}% fair, ${vital.poor}% poor`}
        >
          {shares.map(({ key, share, bar }) =>
            share > 0 ? <div key={key} className={cn("min-w-1 rounded-sm", bar)} style={{ flexGrow: share }} /> : null
          )}
        </div>
        <div className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground tabular-nums">
          {shares.map(({ key, share, bar }) => (
            <span key={key} className="flex items-center gap-1">
              <span className={cn("size-2 rounded-sm", bar)} />
              {key} {share}%
            </span>
          ))}
        </div>
      </CardContent>
      <CardFooter className="flex-col items-start gap-1 text-xs text-muted-foreground">
        <span>{hint}, for 3 in 4 visitors.</span>
        <span className="tabular-nums">
          Half under {format(vital.p50)} · 1 in 20 over {format(vital.p95)}
        </span>
      </CardFooter>
    </Card>
  )
}

const CHARTED = {
  lcp_ms: { name: "LCP", format: milliseconds },
  inp_ms: { name: "INP", format: milliseconds },
  cls: { name: "CLS", format: shift },
} as const

type Charted = keyof typeof CHARTED

const columns: Column<Omit<Group, "name">>[] = [
  { key: "samples", title: "Loads", value: (row) => count(row.samples) },
  { key: "lcp", title: "LCP", value: (row) => milliseconds(row.lcp_ms) },
  { key: "inp", title: "INP", value: (row) => milliseconds(row.inp_ms) },
  { key: "cls", title: "CLS", value: (row) => shift(row.cls) },
  { key: "ttfb", title: "First byte", value: (row) => milliseconds(row.ttfb_ms) },
  { key: "rating", title: "", value: (row) => <Rated rating={row.rating} /> },
]

function Timeline({ rows }: { rows: { name: string; at: number | null; hint: string }[] }) {
  const known = rows.filter((row): row is { name: string; at: number; hint: string } => row.at != null)

  return (
    <Rows
      rows={known}
      name={(row) => row.name}
      weight={(row) => row.at}
      columns={[{ key: "at", title: "After", value: (row) => milliseconds(row.at) }]}
    />
  )
}

export function Errors({ errors }: { errors: ScriptError[] }) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Errors in visitors' browsers</CardTitle>
        <CardDescription>
          Scripts that failed, most frequent first. Messages are stored without what could identify somebody.
        </CardDescription>
      </CardHeader>
      <CardContent>
        {errors.length === 0 ? (
          <Empty className="border-0 p-6">
            <EmptyHeader>
              <EmptyDescription>No script failed for a visitor.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        ) : (
          <Table>
            <TableHeader>
              <TableRow className="hover:bg-transparent">
                <TableHead>Message</TableHead>
                <TableHead>Where</TableHead>
                <TableHead className="text-right">Times</TableHead>
                <TableHead className="text-right">Visitors</TableHead>
                <TableHead>Browsers</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {errors.slice(0, 15).map((error) => (
                <TableRow key={error.message + error.source}>
                  <TableCell className="max-w-0 w-1/2">
                    <span className="block truncate font-medium" title={`${error.message}\n${error.pages.join(", ")}`}>
                      {error.message}
                    </span>
                  </TableCell>
                  <TableCell className="font-mono text-xs text-muted-foreground">{error.source || "–"}</TableCell>
                  <TableCell className="text-right tabular-nums">{count(error.count)}</TableCell>
                  <TableCell className="text-right tabular-nums">{count(error.visitors)}</TableCell>
                  <TableCell>
                    <div className="flex flex-wrap gap-1">
                      {error.browsers.map((browser) => (
                        <Badge key={browser} variant="secondary">
                          {browser}
                        </Badge>
                      ))}
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </CardContent>
    </Card>
  )
}

/** Real user monitoring: how the site behaved in its visitors' browsers. */
export function RealUsers({
  speed,
  errors,
  onPick,
}: {
  speed: Speed | null
  errors: ScriptError[]
  onPick: (key: string) => (value: string) => void
}) {
  const [metric, setMetric] = useState<Charted>("lcp_ms")

  if (!speed) {
    return (
      <div className="flex flex-col gap-4">
        <Card>
          <CardContent>
            <Empty className="border-0">
              <EmptyHeader>
                <EmptyTitle>No real-user measurements yet</EmptyTitle>
                <EmptyDescription>
                  Add the script to the head of your pages to see how fast they are for real visitors, on their
                  devices and networks.
                </EmptyDescription>
              </EmptyHeader>
              <code className="rounded-md bg-muted px-3 py-2 font-mono text-xs">
                {'<script defer src="/_analytics/script.js"></script>'}
              </code>
            </Empty>
          </CardContent>
        </Card>
        <Errors errors={errors} />
      </div>
    )
  }

  const grouped = (rows: Group[], filter?: string) => (
    <Rows
      rows={rows}
      name={(row) => row.name}
      weight={(row) => row.samples}
      columns={columns}
      onPick={filter ? onPick(filter) : undefined}
      empty={filter === "country" ? "Countries need a proxy that names them." : "Nothing yet."}
    />
  )

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-5">
        {speed.vitals.map((vital) => (
          <VitalCard key={vital.name} vital={vital} />
        ))}
      </div>

      <Card>
        <CardHeader>
          <CardTitle>{CHARTED[metric].name} over time</CardTitle>
          <CardDescription>
            The 75th percentile of {count(speed.samples)} page loads measured in visitors' browsers.
          </CardDescription>
          <CardAction>
            <ToggleGroup
              variant="outline"
              size="sm"
              value={[metric]}
              onValueChange={(values) => values[0] && setMetric(values[0] as Charted)}
            >
              {(Object.keys(CHARTED) as Charted[]).map((key) => (
                <ToggleGroupItem key={key} value={key}>
                  {CHARTED[key].name}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </CardAction>
        </CardHeader>
        <CardContent>
          <TrendChart
            points={speed.series.map((point) => ({ at: point.at, value: point[metric] }))}
            label={CHARTED[metric].name}
            format={CHARTED[metric].format}
          />
        </CardContent>
      </Card>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
        <Breakdown
          className="xl:col-span-2"
          title="Slow for whom"
          views={[
            {
              name: "Page",
              content: (
                <Rows
                  rows={speed.pages}
                  name={(row) => row.path}
                  weight={(row) => row.samples}
                  columns={columns}
                  onPick={onPick("path")}
                />
              ),
            },
            { name: "Device", content: grouped(speed.devices, "device") },
            { name: "Browser", content: grouped(speed.browsers, "browser") },
            { name: "Country", content: grouped(speed.countries, "country") },
            { name: "Connection", content: grouped(speed.connections) },
          ]}
        />
        <Breakdown
          title="Where the time goes"
          views={[
            {
              name: "Page loads",
              content: speed.loading ? (
                <Timeline
                  rows={[
                    { name: "DNS", at: speed.loading.dns_ms, hint: "Looking up the name" },
                    {
                      name: "Connected",
                      at:
                        speed.loading.dns_ms != null && speed.loading.connect_ms != null
                          ? speed.loading.dns_ms + speed.loading.connect_ms
                          : null,
                      hint: "With the TLS handshake",
                    },
                    { name: "First byte", at: speed.loading.ttfb_ms, hint: "Network and server" },
                    { name: "Document ready", at: speed.loading.dom_ms, hint: "Read, and its scripts ran" },
                    { name: "Loaded", at: speed.loading.load_ms, hint: "Everything the page asked for" },
                  ]}
                />
              ) : (
                <Timeline rows={[]} />
              ),
            },
            {
              name: "Page changes",
              content: speed.page_changes ? (
                <Timeline
                  rows={[
                    { name: "Half of them under", at: speed.page_changes.p50_ms, hint: "" },
                    { name: "3 in 4 under", at: speed.page_changes.p75_ms, hint: "" },
                    { name: "1 in 20 over", at: speed.page_changes.p95_ms, hint: "" },
                  ]}
                />
              ) : (
                <Timeline rows={[]} />
              ),
            },
          ]}
        />
      </div>

      <Errors errors={errors} />
    </div>
  )
}
