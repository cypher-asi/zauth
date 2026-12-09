import { useState } from 'react'
import { Link, Navigate, useLocation, useNavigate } from 'react-router-dom'
import { Layout } from '@/components/Layout'
import { OAuthButtons } from '@/components/OAuthButtons'
import { loadVault, vaultSummary } from '@/session/storage'
import { useSession } from '@/session/useSession'
import { DeviceSignInForm } from './DeviceSignInForm'
import { EmailSignInForm } from './EmailSignInForm'
import { WalletSignInForm } from './WalletSignInForm'

type Tab = 'device' | 'email' | 'wallet'

const TABS: { id: Tab; label: string }[] = [
  { id: 'device', label: 'Keys on this device' },
  { id: 'email', label: 'Email' },
  { id: 'wallet', label: 'Wallet' },
]

export function SignIn() {
  const { session } = useSession()
  const navigate = useNavigate()
  const location = useLocation()
  const [vault] = useState(() => loadVault())
  const summary = vaultSummary(vault)
  const [tab, setTab] = useState<Tab>(summary ? 'device' : 'email')
  const from = (location.state as { from?: string } | null)?.from ?? '/account'

  if (session) return <Navigate to={from} replace />
  const done = () => navigate(from, { replace: true })

  return (
    <Layout narrow>
      <h1>Sign in</h1>
      <div className="tabs" role="tablist" aria-label="Sign-in method">
        {TABS.map((t) => (
          <button key={t.id} type="button" role="tab" className="tab" aria-selected={tab === t.id} onClick={() => setTab(t.id)}>
            {t.label}
          </button>
        ))}
      </div>
      <div role="tabpanel">
        {tab === 'email' && <EmailSignInForm onSignedIn={done} />}
        {tab === 'wallet' && <WalletSignInForm onSignedIn={done} />}
        {tab === 'device' && vault && summary && <DeviceSignInForm vault={vault} summary={summary} onSignedIn={done} />}
        {tab === 'device' && !summary && (
          <div className="stack">
            <p className="muted">This browser has no account keys yet.</p>
            <Link to="/join" className="btn btn-secondary btn-block">
              Add this browser to my account
            </Link>
            <Link to="/recover" className="btn btn-secondary btn-block">
              Recover with recovery phrases
            </Link>
          </div>
        )}
      </div>
      <section className="divided" aria-labelledby="oauth-title">
        <h2 id="oauth-title" className="small muted">
          Or continue with
        </h2>
        <OAuthButtons purpose="signin" returnTo={from} />
      </section>
      <p className="muted small">
        New to zid? <Link to="/signup">Create an account</Link>
        {summary && (
          <>
            {' · '}
            <Link to="/recover">Lost your passphrase?</Link>
          </>
        )}
      </p>
    </Layout>
  )
}
