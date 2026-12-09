import { useState } from 'react'
import { Link } from 'react-router-dom'
import { listMachines } from '@/api/zid'
import { Layout } from '@/components/Layout'
import { useLoad } from '@/lib/hooks'
import { tokenSubject } from '@/lib/jwt'
import { loadVault, vaultSummary } from '@/session/storage'
import { useSession } from '@/session/useSession'
import { ApproveDevice } from './devices/ApproveDevice'
import { DeviceList } from './devices/DeviceList'
import { Heading, Text } from '@cypher-asi/zui'
import { PageTitle } from '@/components/PageTitle'

export function Devices() {
  const { call, session } = useSession()
  const [state, reload] = useLoad(() => listMachines(call), [call])
  const [vault] = useState(() => loadVault())
  const summary = vaultSummary(vault)
  const identityId = session ? tokenSubject(session.accessToken) : null
  const ownsVault = vault && summary && summary.identity_id === identityId

  return (
    <Layout>
      <PageTitle>Devices</PageTitle>
      <Text variant="muted">Devices that can sign in to your account. Remove any you no longer use or don't recognise.</Text>
      <DeviceList state={state} reload={reload} />
      {ownsVault ? (
        <ApproveDevice vault={vault} summary={summary} onApproved={reload} />
      ) : (
        <section className="card">
          <Heading level={2}>Add a device</Heading>
          <Text variant="muted">
            Adding devices with their own keys needs an account that keeps its own keys, approved from a browser that
            holds them. Accounts managed by zid sign in on any device with email and password. To move a self-custody
            account onto this browser, use <Link to="/recover">recovery phrases</Link>.
          </Text>
        </section>
      )}
    </Layout>
  )
}
