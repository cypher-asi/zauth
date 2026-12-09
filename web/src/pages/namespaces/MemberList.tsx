import { useState } from 'react'
import { removeMember, updateMember } from '@/api/namespaces'
import type { Namespace, NamespaceMember, NamespaceRole } from '@/api/types'
import { Alert } from '@/components/Alert'
import { Button } from '@/components/Button'
import { formatDate } from '@/lib/format'
import { useAction } from '@/lib/hooks'
import { assignableRoles, canManage, ROLE_LABELS } from '@/lib/namespaces'
import { useSession } from '@/session/useSession'
import { Code, Heading, Text } from '@cypher-asi/zui'

interface MemberListProps {
  namespace: Namespace
  members: NamespaceMember[]
  role: NamespaceRole | null
  me: string | null
  onChanged: () => void
  onLeft: () => void
}

export function MemberList({ namespace, members, role, me, onChanged, onLeft }: MemberListProps) {
  const { call } = useSession()
  const { busy, error, run } = useAction()
  const [notice, setNotice] = useState<string | null>(null)
  const id = namespace.namespace_id

  const changeRole = async (member: NamespaceMember, next: NamespaceRole) => {
    setNotice(null)
    const updated = await run(() => updateMember(call, id, member.identity_id, next))
    if (updated) setNotice(`Role changed to ${ROLE_LABELS[updated.role]}.`)
    onChanged()
  }

  const remove = async (member: NamespaceMember) => {
    const self = member.identity_id === me
    const question = self ? `Leave “${namespace.name}”?` : `Remove ${member.identity_id} from “${namespace.name}”?`
    if (!window.confirm(question)) return
    setNotice(null)
    const done = await run(async () => (await removeMember(call, id, member.identity_id), true))
    if (done && self) return onLeft()
    if (done) setNotice('Member removed.')
    onChanged()
  }

  return (
    <section className="card" aria-labelledby="members-title">
      <Heading level={2} id="members-title">Members</Heading>
      {error && <Alert kind="error">{error}</Alert>}
      {notice && <Alert kind="success">{notice}</Alert>}
      <ul className="list">
        {members.map((m) => (
          <MemberRow key={m.identity_id} member={m} role={role} me={me} busy={busy} onRole={changeRole} onRemove={remove} />
        ))}
      </ul>
    </section>
  )
}

interface MemberRowProps {
  member: NamespaceMember
  role: NamespaceRole | null
  me: string | null
  busy: boolean
  onRole: (member: NamespaceMember, next: NamespaceRole) => void
  onRemove: (member: NamespaceMember) => void
}

function MemberRow({ member, role, me, busy, onRole, onRemove }: MemberRowProps) {
  const self = member.identity_id === me
  const manageable = !self && canManage(role, member.role)
  const roles = assignableRoles(role)
  return (
    <li>
      <div>
        <div className="row">
          <Code>{member.identity_id}</Code>
          {self && <span className="badge badge-accent">You</span>}
        </div>
        <Text as="span" variant="muted" size="sm">Joined {formatDate(member.joined_at)}</Text>
      </div>
      <div className="row">
        {manageable && roles.length > 1 ? (
          <select
            className="inline-select"
            aria-label={`Role of ${member.identity_id}`}
            value={member.role}
            disabled={busy}
            onChange={(e) => onRole(member, e.target.value as NamespaceRole)}
          >
            {roles.map((r) => (
              <option key={r} value={r}>
                {ROLE_LABELS[r]}
              </option>
            ))}
          </select>
        ) : (
          <span className="badge">{ROLE_LABELS[member.role]}</span>
        )}
        {(manageable || (self && member.role !== 'owner')) && (
          <Button variant="danger" busy={busy} onClick={() => onRemove(member)}>
            {self ? 'Leave' : 'Remove'}
          </Button>
        )}
      </div>
    </li>
  )
}
