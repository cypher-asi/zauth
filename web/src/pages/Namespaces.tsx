import { Link } from 'react-router-dom'
import { listNamespaces } from '@/api/namespaces'
import { AsyncView } from '@/components/AsyncView'
import { Layout } from '@/components/Layout'
import { formatDate } from '@/lib/format'
import { useLoad } from '@/lib/hooks'
import { tokenNamespace, tokenSubject } from '@/lib/jwt'
import { useSession } from '@/session/useSession'
import { CreateNamespaceForm } from './namespaces/CreateNamespaceForm'
import { Heading, Text } from '@cypher-asi/zui'
import { ButtonLink } from '@/components/ButtonLink'
import { PageTitle } from '@/components/PageTitle'

export function Namespaces() {
  const { call, session } = useSession()
  const [state, reload] = useLoad(() => listNamespaces(call), [call])
  const me = session ? tokenSubject(session.accessToken) : null
  const defaultNamespace = session ? tokenNamespace(session.accessToken) : null

  return (
    <Layout>
      <PageTitle>Namespaces</PageTitle>
      <Text variant="muted">
        Namespaces group accounts, for example a team or an app. You can create your own and add other zid accounts
        to them.
      </Text>
      <CreateNamespaceForm onCreated={reload} />
      <section className="card" aria-labelledby="namespaces-title">
        <Heading level={2} id="namespaces-title">Your namespaces</Heading>
        <AsyncView state={state} onRetry={reload}>
          {(namespaces) =>
            namespaces.length === 0 ? (
              <Text variant="muted">You are not in any namespace yet.</Text>
            ) : (
              <ul className="list">
                {namespaces.map((ns) => (
                  <li key={ns.namespace_id}>
                    <div>
                      <div className="row">
                        <Link to={`/account/namespaces/${ns.namespace_id}`}>
                          <strong>{ns.name}</strong>
                        </Link>
                        {ns.namespace_id === defaultNamespace && <span className="badge badge-accent">Default</span>}
                        {ns.owner_identity_id === me && <span className="badge">Owner</span>}
                        {!ns.active && <span className="badge badge-danger">Deactivated</span>}
                      </div>
                      <Text as="span" variant="muted" size="sm">Created {formatDate(ns.created_at)}</Text>
                    </div>
                    <ButtonLink to={`/account/namespaces/${ns.namespace_id}`} variant="secondary">
                      Open
                    </ButtonLink>
                  </li>
                ))}
              </ul>
            )
          }
        </AsyncView>
      </section>
    </Layout>
  )
}
