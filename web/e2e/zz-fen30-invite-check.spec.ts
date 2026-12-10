/** THROWAWAY flow check for the invite UI (FEN30); deleted before shipping. */
import { expect, test, type Page } from '@playwright/test'
import { createWalletAccount, isolate, signInAs, watchConsole } from './support'

test.beforeEach(async ({ page }) => {
  await isolate(page)
})

const row = (page: Page, text: string) => page.getByRole('listitem').filter({ hasText: text })

async function createAndOpen(page: Page, name: string): Promise<string> {
  await page.goto('/account/namespaces')
  await page.getByRole('textbox', { name: 'Name', exact: true }).fill(name)
  await page.getByRole('button', { name: 'Create namespace' }).click()
  await expect(page.getByText(`Namespace “${name}” created.`)).toBeVisible()
  await row(page, name).getByRole('link', { name: 'Open' }).click()
  await expect(page.getByRole('heading', { level: 1, name })).toBeVisible()
  return page.url().split('/').pop() ?? ''
}

async function invite(page: Page, id: string, role: 'Admin' | 'Member') {
  await page.getByRole('textbox', { name: 'Account ID' }).fill(id)
  await page.getByRole('combobox', { name: 'Role', exact: true }).selectOption({ label: role })
  await page.getByRole('button', { name: 'Invite member' }).click()
}

test('invite, accept, decline, void invite, already member, personal namespace', async ({ page }) => {
  const clean = watchConsole(page)
  page.on('dialog', (dialog) => dialog.accept())
  const owner = (await createWalletAccount()).login
  const other = (await createWalletAccount()).login
  const otherId = other.identity_id ?? ''

  await signInAs(page, owner, '/account/namespaces')
  await expect(page.getByRole('heading', { name: 'Your namespaces' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Pending invites' })).toHaveCount(0)

  await createAndOpen(page, 'Accept team')
  await invite(page, otherId, 'Admin')
  await expect(page.getByText('Invite sent. They become a member once they accept it on their Namespaces page.')).toBeVisible()
  await expect(row(page, otherId)).toHaveCount(0)
  await page.screenshot({ path: '/tmp/fen30-invite-sent.png', fullPage: true })
  await createAndOpen(page, 'Decline team')
  await invite(page, otherId, 'Member')
  const voidId = await createAndOpen(page, 'Void team')
  await invite(page, otherId, 'Member')

  await signInAs(page, other, '/account/namespaces')
  await expect(page.getByRole('heading', { name: 'Pending invites' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Accept invite to Accept team' })).toBeVisible()
  await page.screenshot({ path: '/tmp/fen30-pending.png', fullPage: true })

  // Void the third invite behind the page's back, then try to accept it.
  const res = await page.request.post(`/v1/namespaces/${voidId}/invites/decline`, {
    headers: { Authorization: `Bearer ${other.access_token}` },
  })
  expect(res.status()).toBe(204)
  await page.getByRole('button', { name: 'Accept invite to Void team' }).click()
  await expect(page.getByText('This invite has expired or is no longer valid.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Accept invite to Void team' })).toHaveCount(0)

  await page.getByRole('button', { name: 'Accept invite to Accept team' }).click()
  await expect(page.getByText('You joined “Accept team” as Admin.')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Accept team' })).toBeVisible()

  await page.getByRole('button', { name: 'Decline invite to Decline team' }).click()
  await expect(page.getByText('Invite declined.')).toBeVisible()
  await expect(page.getByText('No more pending invites.')).toBeVisible()
  await page.screenshot({ path: '/tmp/fen30-done.png', fullPage: true })

  // Inviting an existing member is a clear error.
  await signInAs(page, owner, '/account/namespaces')
  await row(page, 'Accept team').getByRole('link', { name: 'Open' }).click()
  await expect(row(page, otherId)).toBeVisible()
  await invite(page, otherId, 'Member')
  await expect(page.getByText('That account is already a member of this namespace.')).toBeVisible()

  // The personal namespace offers no deactivate or delete.
  await page.goto(`/account/namespaces/${owner.identity_id ?? ''}`)
  await expect(page.getByText("This is your personal namespace, so it can't be deactivated or deleted.")).toBeVisible()
  await expect(page.getByRole('button', { name: 'Deactivate' })).toHaveCount(0)
  clean()
})
