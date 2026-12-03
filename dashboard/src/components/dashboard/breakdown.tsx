import type { ReactNode } from "react"

import { Card, CardAction, CardContent, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader } from "@/components/ui/empty"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { cn } from "@/lib/utils"

export type Column<T> = {
  key: string
  title: string
  value: (row: T) => ReactNode
}

/** A list of rows, each with a bar for its share of the largest. Clicking a row filters by it. */
export function Rows<T>({
  rows,
  name,
  weight,
  columns,
  onPick,
  empty = "Nothing yet.",
}: {
  rows: T[]
  name: (row: T) => string
  weight: (row: T) => number
  columns: Column<T>[]
  onPick?: (name: string) => void
  empty?: string
}) {
  if (rows.length === 0) {
    return (
      <Empty className="border-0 p-6">
        <EmptyHeader>
          <EmptyDescription>{empty}</EmptyDescription>
        </EmptyHeader>
      </Empty>
    )
  }
  const most = Math.max(1, ...rows.map(weight))

  return (
    <Table>
      <TableHeader>
        <TableRow className="hover:bg-transparent">
          <TableHead />
          {columns.map((column) => (
            <TableHead key={column.key} className="text-right">
              {column.title}
            </TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows.slice(0, 10).map((row) => (
          <TableRow
            key={name(row)}
            className={cn(onPick && "cursor-pointer")}
            tabIndex={onPick ? 0 : undefined}
            onClick={onPick && (() => onPick(name(row)))}
            onKeyDown={onPick && ((event) => event.key === "Enter" && onPick(name(row)))}
          >
            <TableCell className="relative w-full max-w-0">
              <div
                className="absolute inset-y-1 left-0 rounded-r-sm bg-chart-1/15"
                style={{ width: `${(weight(row) / most) * 100}%` }}
              />
              <span className="relative block truncate" title={name(row)}>
                {name(row)}
              </span>
            </TableCell>
            {columns.map((column) => (
              <TableCell key={column.key} className="text-right tabular-nums">
                {column.value(row)}
              </TableCell>
            ))}
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}

/** A card whose content is one of several views, picked with tabs in its header. */
export function Breakdown({
  title,
  views,
  className,
}: {
  title: string
  views: { name: string; content: ReactNode }[]
  className?: string
}) {
  return (
    <Tabs defaultValue={views[0].name} className={className}>
      <Card className="h-full">
        <CardHeader>
          <CardTitle>{title}</CardTitle>
          {views.length > 1 && (
            <CardAction>
              <TabsList>
                {views.map((view) => (
                  <TabsTrigger key={view.name} value={view.name}>
                    {view.name}
                  </TabsTrigger>
                ))}
              </TabsList>
            </CardAction>
          )}
        </CardHeader>
        <CardContent>
          {views.map((view) => (
            <TabsContent key={view.name} value={view.name}>
              {view.content}
            </TabsContent>
          ))}
        </CardContent>
      </Card>
    </Tabs>
  )
}
