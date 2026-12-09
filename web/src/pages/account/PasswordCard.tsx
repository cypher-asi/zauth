import { useState } from 'react'
import { Link } from 'react-router-dom'
import { Alert } from '@/components/Alert'
import { Button } from '@/components/Button'
import { useEmailStatus } from '@/session/useEmailStatus'
import { ChangePasswordForm } from './ChangePasswordForm'
import { Heading, Text } from '@cypher-asi/zui'

/** The account's email sign-in and its password; hidden without an email. */
export function PasswordCard() {
  const { state } = useEmailStatus()
  const [changing, setChanging] = useState(false)
  const [done, setDone] = useState(false)

  if (state.status !== 'known') return null

  const onDone = () => {
    setChanging(false)
    setDone(true)
  }

  return (
    <section className="card" aria-labelledby="password-title">
      <div className="card-header">
        <Heading level={2} id="password-title">Email and password</Heading>
        {!changing && (
          <Button
            variant="secondary"
            onClick={() => {
              setDone(false)
              setChanging(true)
            }}
          >
            Change password
          </Button>
        )}
      </div>
      <p>
        You sign in as <strong>{state.email}</strong>
        {state.verified ? '.' : ' (not verified yet).'}
      </p>
      {done && <Alert kind="success">Password changed. Your other devices and sessions were signed out.</Alert>}
      {changing && <ChangePasswordForm email={state.email} onDone={onDone} onCancel={() => setChanging(false)} />}
      {!changing && (
        <Text variant="muted" size="sm">
          Forgot it?{' '}
          <Link to="/forgot-password" state={{ email: state.email }}>
            Reset it by email
          </Link>
        </Text>
      )}
    </section>
  )
}
