import { Navigate } from 'react-router-dom'
import { Layout } from '@/components/Layout'
import { useSession } from '@/session/useSession'
import { Text } from '@cypher-asi/zui'
import { ButtonLink } from '@/components/ButtonLink'
import { PageTitle } from '@/components/PageTitle'

export function Welcome() {
  const { session } = useSession()
  if (session) return <Navigate to="/account" replace />
  return (
    <Layout narrow>
      <PageTitle>Your zid account</PageTitle>
      <Text variant="muted">
        One identity for zero.tech apps. Keep your keys on your own devices, or let zid manage them behind an email and
        password.
      </Text>
      <div className="stack">
        <ButtonLink to="/signup" block>
          Create an account
        </ButtonLink>
        <ButtonLink to="/signin" variant="secondary" block>
          Sign in
        </ButtonLink>
      </div>
    </Layout>
  )
}
