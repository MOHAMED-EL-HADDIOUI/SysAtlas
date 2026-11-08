import type { ReactNode } from 'react'
import { ErrorState, Loading } from '@/components/shared/States'
import { Page } from '@/components/shared/Page'
import { useSnapshot } from '@/hooks/useSnapshot'
import type { SystemSnapshot } from '@/types'

/**
 * Standard page wrapper: handles the shared snapshot's loading and error
 * states, then hands the snapshot to the page body.
 */
export function SnapshotPage({
  title,
  description,
  actions,
  children,
}: {
  title: string
  description?: string
  actions?: ReactNode
  children: (snapshot: SystemSnapshot) => ReactNode
}) {
  const { snapshot, loading, error, refresh } = useSnapshot()
  return (
    <Page title={title} description={description} actions={actions}>
      {error && !snapshot ? (
        <ErrorState message={error} onRetry={refresh} />
      ) : !snapshot ? (
        <Loading label={loading ? 'Collecting real system data…' : 'Loading…'} />
      ) : (
        children(snapshot)
      )}
    </Page>
  )
}
