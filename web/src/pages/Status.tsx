import { AsyncView } from '@/components/AsyncView'
import { Layout } from '@/components/Layout'
import { getHealth, getJwks, getReadiness, introspect } from '@/api/zid'
import { formatDate } from '@/lib/format'
import { useLoad } from '@/lib/hooks'
import { decodeJwtClaims } from '@/lib/jwt'
import { useSession } from '@/session/useSession'
import { Code, Heading, Text } from '@cypher-asi/zui'
import { PageTitle } from '@/components/PageTitle'

/** Diagnostics: service health and, when signed in, the current token. */
export function Status() {
  const [health, reloadHealth] = useLoad(() => Promise.all([getHealth(), getReadiness()]), [])
  const [jwks, reloadJwks] = useLoad(() => getJwks(), [])

  return (
    <Layout>
      <PageTitle>Service status</PageTitle>
      <section className="card" aria-labelledby="health-title">
        <Heading level={2} id="health-title">Health</Heading>
        <AsyncView state={health} onRetry={reloadHealth}>
          {([live, ready]) => (
            <dl className="facts">
              <dt>Server</dt>
              <dd>
                {live.status} (version {live.version})
              </dd>
              <dt>Readiness</dt>
              <dd>
                {ready.status}, database {ready.database}
              </dd>
              <dt>Checked</dt>
              <dd>{formatDate(live.timestamp)}</dd>
            </dl>
          )}
        </AsyncView>
      </section>
      <section className="card" aria-labelledby="jwks-title">
        <Heading level={2} id="jwks-title">Token signing keys</Heading>
        <Text variant="muted" size="sm">
          Published at <Code>/.well-known/jwks.json</Code> for services that verify zid access tokens.
        </Text>
        <AsyncView state={jwks} onRetry={reloadJwks}>
          {(data) => <pre className="json">{JSON.stringify(data, null, 2)}</pre>}
        </AsyncView>
      </section>
      <TokenCard />
    </Layout>
  )
}

function TokenCard() {
  const { session, call } = useSession()
  const [state, reload] = useLoad(
    () => (session ? introspect(call, session.accessToken) : Promise.resolve(null)),
    [session?.accessToken],
  )
  if (!session) return null
  return (
    <section className="card" aria-labelledby="token-title">
      <Heading level={2} id="token-title">Current access token</Heading>
      <Heading level={3}>Claims</Heading>
      <pre className="json">{JSON.stringify(decodeJwtClaims(session.accessToken), null, 2)}</pre>
      <Heading level={3}>Server introspection</Heading>
      <AsyncView state={state} onRetry={reload}>
        {(data) => <pre className="json">{JSON.stringify(data, null, 2)}</pre>}
      </AsyncView>
    </section>
  )
}
