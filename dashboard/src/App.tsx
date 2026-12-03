import { XIcon } from "lucide-react"
import { useState } from "react"

import { Breakdown, type Column, Rows } from "@/components/dashboard/breakdown"
import { RealUsers } from "@/components/dashboard/real-users"
import { METRICS, type Metric, StatCards } from "@/components/dashboard/stat-cards"
import { TokenForm } from "@/components/dashboard/token-form"
import { TrendChart } from "@/components/dashboard/trend-chart"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader } from "@/components/ui/empty"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { type Filter, type Funnel, type Page, type Reached, type Report, type Row, useReport } from "@/lib/api"
import { count, duration, percent } from "@/lib/format"

const PERIODS = [
  { key: "today", title: "Today" },
  { key: "yesterday", title: "Yesterday" },
  { key: "7d", title: "7 days" },
  { key: "30d", title: "30 days" },
  { key: "month", title: "Month" },
  { key: "12mo", title: "12 months" },
]
const TOKEN_KEY = "analytics_token"

const visitors: Column<Row>[] = [
  { key: "visitors", title: "Visitors", value: (row) => count(row.visitors) },
  { key: "bounce", title: "Bounce", value: (row) => percent(row.bounce_rate) },
]
const reached: Column<Reached>[] = [
  { key: "visitors", title: "Visitors", value: (row) => count(row.visitors) },
  { key: "count", title: "Times", value: (row) => count(row.count) },
  { key: "rate", title: "Of all", value: (row) => percent(row.conversion_rate) },
]

function Funnels({ funnels }: { funnels: Funnel[] }) {
  if (funnels.length === 0) {
    return (
      <Empty className="border-0 p-6">
        <EmptyHeader>
          <EmptyDescription>Name a funnel with analytics::funnel(..) to see where visitors drop out.</EmptyDescription>
        </EmptyHeader>
      </Empty>
    )
  }

  return (
    <div className="flex flex-col gap-6">
      {funnels.map((funnel) => (
        <div key={funnel.name} className="flex flex-col gap-3">
          <div className="text-sm font-medium">{funnel.name}</div>
          <ol className="flex flex-col gap-3">
            {funnel.steps.map((step, index) => (
              <li key={step.step} className="flex flex-col gap-1">
                <div className="flex justify-between gap-2 text-sm">
                  <span className="truncate">
                    {index + 1}. {step.step}
                  </span>
                  <span className="text-muted-foreground tabular-nums">
                    {count(step.visitors)} · {step.overall_rate}%
                  </span>
                </div>
                <div className="h-2 rounded-full bg-muted">
                  <div className="h-full rounded-full bg-chart-1" style={{ width: `${step.overall_rate}%` }} />
                </div>
              </li>
            ))}
          </ol>
        </div>
      ))}
    </div>
  )
}

function Visitors({
  report,
  onPick,
}: {
  report: Report
  onPick: (key: string) => (value: string) => void
}) {
  const [metric, setMetric] = useState<Metric>("visitors")
  const title = METRICS.find(({ key }) => key === metric)!.title
  const named = (rows: Row[], filter?: string, empty?: string) => (
    <Rows
      rows={rows}
      name={(row) => row.name}
      weight={(row) => row.visitors}
      columns={visitors}
      onPick={filter ? onPick(filter) : undefined}
      empty={empty}
    />
  )
  const pages = (key: "visitors" | "entries" | "exits", columns: Column<Page>[]) => (
    <Rows
      rows={[...report.pages].sort((a, b) => b[key] - a[key]).filter((page) => page[key] > 0)}
      name={(page) => page.path}
      weight={(page) => page[key]}
      columns={columns}
      onPick={onPick("path")}
    />
  )

  return (
    <div className="flex flex-col gap-4">
      <StatCards report={report} metric={metric} onMetric={setMetric} />

      <Card>
        <CardHeader>
          <CardTitle>{title}</CardTitle>
          <CardDescription>
            {report.period.from === report.period.to
              ? report.period.from
              : `${report.period.from} to ${report.period.to}`}
            , by {report.period.bucket}
          </CardDescription>
        </CardHeader>
        <CardContent>
          <TrendChart
            points={report.series.map((point) => ({ at: point.at, value: point[metric] }))}
            label={title}
            format={count}
          />
        </CardContent>
      </Card>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2 xl:grid-cols-3">
        <Breakdown
          title="Pages"
          views={[
            {
              name: "Top",
              content: pages("visitors", [
                { key: "visitors", title: "Visitors", value: (page) => count(page.visitors) },
                { key: "views", title: "Views", value: (page) => count(page.pageviews) },
                { key: "time", title: "Time", value: (page) => (page.seconds == null ? "–" : duration(page.seconds)) },
              ]),
            },
            {
              name: "Entry",
              content: pages("entries", [{ key: "entries", title: "Entries", value: (page) => count(page.entries) }]),
            },
            {
              name: "Exit",
              content: pages("exits", [{ key: "exits", title: "Exits", value: (page) => count(page.exits) }]),
            },
          ]}
        />
        <Breakdown
          title="Sources"
          views={[
            { name: "Source", content: named(report.sources, "source") },
            { name: "Channel", content: named(report.channels, "channel") },
            { name: "Campaign", content: named(report.campaigns, "campaign") },
          ]}
        />
        <Breakdown
          title="Places"
          views={[
            {
              name: "Country",
              content: named(report.countries, "country", "Countries need a proxy that names them, such as Cloudflare."),
            },
            { name: "Language", content: named(report.languages, "language") },
          ]}
        />
        <Breakdown
          title="Devices"
          views={[
            { name: "Device", content: named(report.devices, "device") },
            { name: "Browser", content: named(report.browsers, "browser") },
            { name: "System", content: named(report.systems, "os") },
            { name: "Screen", content: named(report.screens, undefined, "Screen sizes need the script.") },
          ]}
        />
        <Breakdown
          title="Goals and events"
          views={[
            {
              name: "Goals",
              content: (
                <Rows
                  rows={report.goals}
                  name={(row) => row.name}
                  weight={(row) => row.visitors}
                  columns={reached}
                  empty="Name a goal with analytics::goal(..) to see how many visitors reach it."
                />
              ),
            },
            {
              name: "Events",
              content: (
                <Rows
                  rows={report.events}
                  name={(row) => row.name}
                  weight={(row) => row.count}
                  columns={reached}
                  empty="Record events with analytics::event(..)."
                />
              ),
            },
            { name: "Funnels", content: <Funnels funnels={report.funnels} /> },
          ]}
        />
        <Breakdown
          title="Pages that weren't found"
          views={[
            {
              name: "Asked for",
              content: (
                <Rows
                  rows={report.not_found}
                  name={(row) => row.name}
                  weight={(row) => row.count}
                  columns={[{ key: "count", title: "Times", value: (row) => count(row.count) }]}
                  empty="No page was asked for that doesn't exist."
                />
              ),
            },
          ]}
        />
      </div>
    </div>
  )
}

function Loading() {
  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-4 lg:grid-cols-5">
        {PERIODS.slice(0, 5).map(({ key }) => (
          <Skeleton key={key} className="h-28" />
        ))}
      </div>
      <Skeleton className="h-80" />
    </div>
  )
}

function Dashboard({ token, onDenied }: { token: string; onDenied: () => void }) {
  const [period, setPeriod] = useState("7d")
  const [filter, setFilter] = useState<Filter>({})
  const [view, setView] = useState(() => (location.hash === "#real-users" ? "real-users" : "visitors"))
  const { report, live, error, loading } = useReport(period, filter, token, onDenied)
  const pick = (key: string) => (value: string) => setFilter((current) => ({ ...current, [key]: value }))
  const drop = (key: string) =>
    setFilter((current) => Object.fromEntries(Object.entries(current).filter(([name]) => name !== key)))

  return (
    <div className="mx-auto flex min-h-svh max-w-7xl flex-col gap-4 p-4 md:p-8">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <h1 className="text-xl font-semibold tracking-tight">Analytics</h1>
          {live !== null && (
            <Badge variant="outline">
              <span className="size-2 rounded-full bg-good" />
              {count(live)} on the site now
            </Badge>
          )}
        </div>
        <ToggleGroup
          variant="outline"
          size="sm"
          value={[period]}
          onValueChange={(values) => values[0] && setPeriod(values[0] as string)}
        >
          {PERIODS.map(({ key, title }) => (
            <ToggleGroupItem key={key} value={key}>
              {title}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </header>

      {Object.keys(filter).length > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-sm text-muted-foreground">Only</span>
          {Object.entries(filter).map(([key, value]) => (
            <Button key={key} variant="secondary" size="sm" onClick={() => drop(key)} title="Remove this filter">
              <span className="text-muted-foreground">{key}</span>
              {value}
              <XIcon data-icon="inline-end" />
            </Button>
          ))}
        </div>
      )}

      {error && (
        <Alert variant="destructive">
          <AlertTitle>The report couldn't be read</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}

      {!report ? (
        loading && <Loading />
      ) : (
        <Tabs
          value={view}
          onValueChange={(value) => {
            setView(value as string)
            // The view is part of the address, so that it can be linked to and survives a reload.
            history.replaceState(null, "", value === "visitors" ? location.pathname : `#${value}`)
          }}
        >
          <TabsList>
            <TabsTrigger value="visitors">Visitors</TabsTrigger>
            <TabsTrigger value="real-users">
              Real users
              {report.errors.length > 0 && <Badge variant="secondary">{report.errors.length}</Badge>}
            </TabsTrigger>
          </TabsList>
          <TabsContent value="visitors">
            <Visitors report={report} onPick={pick} />
          </TabsContent>
          <TabsContent value="real-users">
            <RealUsers speed={report.speed} errors={report.errors} onPick={pick} />
          </TabsContent>
        </Tabs>
      )}

      <footer className="mt-auto pt-4 text-xs text-muted-foreground">
        Counted on the server, without cookies. A visitor is a number that changes every day.
      </footer>
    </div>
  )
}

export function App() {
  const [token, setToken] = useState(() => sessionStorage.getItem(TOKEN_KEY) ?? "")
  const [denied, setDenied] = useState(false)

  if (denied) {
    return (
      <TokenForm
        wasRefused={token !== ""}
        onToken={(typed) => {
          sessionStorage.setItem(TOKEN_KEY, typed)
          setToken(typed)
          setDenied(false)
        }}
      />
    )
  }

  return <Dashboard token={token} onDenied={() => setDenied(true)} />
}

export default App
