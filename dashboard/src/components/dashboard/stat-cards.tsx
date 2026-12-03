import { TrendingDownIcon, TrendingUpIcon } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Card, CardAction, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import type { Report } from "@/lib/api"
import { change, count, duration } from "@/lib/format"
import { cn } from "@/lib/utils"

export type Metric = "visitors" | "visits" | "pageviews"

export const METRICS: { key: Metric; title: string; hint: string }[] = [
  { key: "visitors", title: "Visitors", hint: "People, counted once a day" },
  { key: "visits", title: "Visits", hint: "Page views with less than 30 minutes between them" },
  { key: "pageviews", title: "Page views", hint: "Pages that were looked at" },
]

function Change({ percent }: { percent: number | null }) {
  if (percent === null) return null
  const Icon = percent < 0 ? TrendingDownIcon : TrendingUpIcon

  return (
    <Badge variant="outline">
      <Icon data-icon="inline-start" />
      {percent > 0 ? "+" : ""}
      {percent}%
    </Badge>
  )
}

/** The headline numbers. The three that can be charted are buttons that pick the chart's number. */
export function StatCards({
  report,
  metric,
  onMetric,
}: {
  report: Report
  metric: Metric
  onMetric: (metric: Metric) => void
}) {
  const { totals, previous } = report

  return (
    <div className="grid grid-cols-2 gap-4 lg:grid-cols-5">
      {METRICS.map(({ key, title, hint }) => (
        <Card
          key={key}
          role="button"
          tabIndex={0}
          aria-pressed={metric === key}
          onClick={() => onMetric(key)}
          onKeyDown={(event) => (event.key === "Enter" || event.key === " ") && onMetric(key)}
          className={cn("cursor-pointer transition-shadow", metric === key && "ring-2 ring-chart-1")}
        >
          <CardHeader>
            <CardDescription>{title}</CardDescription>
            <CardTitle className="text-2xl font-semibold tabular-nums">{count(totals[key])}</CardTitle>
            <CardAction>
              <Change percent={change(totals[key], previous?.[key])} />
            </CardAction>
          </CardHeader>
          <CardFooter className="text-xs text-muted-foreground">{hint}</CardFooter>
        </Card>
      ))}
      <Card>
        <CardHeader>
          <CardDescription>Bounce rate</CardDescription>
          <CardTitle className="text-2xl font-semibold tabular-nums">{totals.bounce_rate}%</CardTitle>
        </CardHeader>
        <CardFooter className="text-xs text-muted-foreground">
          {previous?.visits ? `${previous.bounce_rate}% in the span before` : "Visits with one page view"}
        </CardFooter>
      </Card>
      <Card>
        <CardHeader>
          <CardDescription>Visit length</CardDescription>
          <CardTitle className="text-2xl font-semibold tabular-nums">{duration(totals.visit_seconds)}</CardTitle>
        </CardHeader>
        <CardFooter className="text-xs text-muted-foreground">{totals.views_per_visit} pages a visit</CardFooter>
      </Card>
    </div>
  )
}
