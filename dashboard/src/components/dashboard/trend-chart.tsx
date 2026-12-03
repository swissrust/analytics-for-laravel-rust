import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from "recharts"

import { type ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from "@/components/ui/chart"
import { step } from "@/lib/format"

type Point = { at: string; value: number | null }

/** One number over time. A step without a measurement is a gap in the line, not a zero. */
export function TrendChart({
  points,
  label,
  format,
}: {
  points: Point[]
  label: string
  format: (value: number) => string
}) {
  const config = { value: { label, color: "var(--chart-1)" } } satisfies ChartConfig

  return (
    <ChartContainer config={config} className="aspect-auto h-64 w-full">
      <AreaChart data={points} margin={{ left: 0, right: 12, top: 8 }} accessibilityLayer>
        <defs>
          <linearGradient id="fill-value" x1="0" y1="0" x2="0" y2="1">
            <stop offset="5%" stopColor="var(--color-value)" stopOpacity={0.25} />
            <stop offset="95%" stopColor="var(--color-value)" stopOpacity={0.02} />
          </linearGradient>
        </defs>
        <CartesianGrid vertical={false} />
        <XAxis dataKey="at" tickLine={false} axisLine={false} tickMargin={8} minTickGap={32} tickFormatter={step} />
        <YAxis
          tickLine={false}
          axisLine={false}
          width={56}
          tickMargin={4}
          allowDecimals
          tickFormatter={(value: number) => format(value)}
        />
        <ChartTooltip
          cursor={{ strokeDasharray: "4 4" }}
          content={
            <ChartTooltipContent
              indicator="line"
              formatter={(value) => (
                <div className="flex w-full items-center justify-between gap-4">
                  <span className="text-muted-foreground">{label}</span>
                  <span className="font-medium tabular-nums">{format(Number(value))}</span>
                </div>
              )}
            />
          }
        />
        <Area
          dataKey="value"
          type="monotone"
          stroke="var(--color-value)"
          strokeWidth={2}
          fill="url(#fill-value)"
          connectNulls={false}
          // The report is read again every minute; a line that redraws itself each time distracts.
          isAnimationActive={false}
          dot={points.length <= 2}
          activeDot={{ r: 4 }}
        />
      </AreaChart>
    </ChartContainer>
  )
}
