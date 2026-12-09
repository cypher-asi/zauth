import { AsyncView } from '@/components/AsyncView'
import { CopyButton } from '@/components/CopyButton'
import { getMyIdentity, getTier } from '@/api/zid'
import { formatDate, tierLabel } from '@/lib/format'
import { useLoad } from '@/lib/hooks'
import { useSession } from '@/session/useSession'
import { Code, Heading } from '@cypher-asi/zui'

const STATUS_LABELS: Record<string, string> = {
  active: 'Active',
  frozen: 'Frozen',
  disabled: 'Disabled',
  deleted: 'Deleted',
}

export function Overview() {
  const { call } = useSession()
  const [state, reload] = useLoad(() => Promise.all([getMyIdentity(call), getTier(call)]), [call])

  return (
    <section className="card" aria-labelledby="overview-title">
      <Heading level={2} id="overview-title">Account</Heading>
      <AsyncView state={state} onRetry={reload}>
        {([identity, tier]) => (
          <dl className="facts">
            <dt>Account ID</dt>
            <dd>
              <div className="row">
                <Code>{identity.identity_id}</Code>
                <CopyButton value={identity.identity_id} />
              </div>
            </dd>
            <dt>Keys</dt>
            <dd>{tierLabel(tier.tier)}</dd>
            <dt>Status</dt>
            <dd>{STATUS_LABELS[identity.status] ?? identity.status}</dd>
            <dt>Created</dt>
            <dd>{formatDate(identity.created_at)}</dd>
          </dl>
        )}
      </AsyncView>
    </section>
  )
}
