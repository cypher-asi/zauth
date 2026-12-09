import { Alert } from '@/components/Alert'
import { AsyncView } from '@/components/AsyncView'
import { Button } from '@/components/Button'
import type { Machine } from '@/api/types'
import { revokeMachine } from '@/api/zid'
import { formatDate } from '@/lib/format'
import { useAction, type AsyncState } from '@/lib/hooks'
import { useSession } from '@/session/useSession'
import { Text } from '@cypher-asi/zui'
import { Section } from '@/components/Section'
import { Badge } from '@/components/Badge'

interface DeviceListProps {
  state: AsyncState<Machine[]>
  reload: () => void
}

export function DeviceList({ state, reload }: DeviceListProps) {
  const { call, session } = useSession()
  const { busy, error, run } = useAction()

  const remove = async (machine: Machine) => {
    const ok = window.confirm(`Remove “${machine.device_name}”? It will be signed out and can no longer sign in.`)
    if (!ok) return
    await run(() => revokeMachine(call, machine.machine_id, 'Removed by the account owner'))
    reload()
  }

  return (
    <Section title="Devices">
      {error && <Alert kind="error">{error}</Alert>}
      <AsyncView state={state} onRetry={reload}>
        {(machines) =>
          machines.length === 0 ? (
            <Text variant="muted">No devices.</Text>
          ) : (
            <ul className="list">
              {machines.map((m) => (
                <li key={m.machine_id}>
                  <div>
                    <div className="row">
                      <strong>{m.device_name}</strong>
                      {m.machine_id === session?.machineId && <Badge tone="accent">This session</Badge>}
                      {m.revoked && <Badge tone="danger">Removed</Badge>}
                    </div>
                    <Text as="div" variant="muted" size="sm">
                      {m.device_platform} · added {formatDate(m.created_at)} · last used {formatDate(m.last_used_at)}
                    </Text>
                  </div>
                  {!m.revoked && m.machine_id !== session?.machineId && (
                    <Button variant="danger" busy={busy} onClick={() => remove(m)}>
                      Remove
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          )
        }
      </AsyncView>
    </Section>
  )
}
