import { type FormEvent, useState } from "react"

import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"

/** Asks for the token that opens the numbers. It is kept for the tab only. */
export function TokenForm({ wasRefused, onToken }: { wasRefused: boolean; onToken: (token: string) => void }) {
  const [typed, setTyped] = useState("")
  const submit = (event: FormEvent) => {
    event.preventDefault()
    onToken(typed.trim())
  }

  return (
    <div className="flex min-h-svh items-center justify-center p-6">
      <Card className="w-full max-w-sm">
        <CardHeader>
          <CardTitle>Analytics</CardTitle>
          <CardDescription>Enter the token to read the numbers.</CardDescription>
        </CardHeader>
        <CardContent>
          <form onSubmit={submit}>
            <FieldGroup>
              <Field data-invalid={wasRefused || undefined}>
                <FieldLabel htmlFor="token">Token</FieldLabel>
                <Input
                  id="token"
                  type="password"
                  autoFocus
                  autoComplete="off"
                  aria-invalid={wasRefused || undefined}
                  value={typed}
                  onChange={(event) => setTyped(event.target.value)}
                />
                <FieldDescription>
                  {wasRefused
                    ? "That token doesn't open the numbers."
                    : "The value of ANALYTICS_TOKEN. It stays in this tab only."}
                </FieldDescription>
              </Field>
              <Button type="submit">Open</Button>
            </FieldGroup>
          </form>
        </CardContent>
      </Card>
    </div>
  )
}
