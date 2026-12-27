import { useEffect, useRef, useState } from "react";

import { NotificationFilter } from "#model/portalTypes";

import { notificationPage } from "#api/notificationPage";

export function useNotificationPages(api, first, refresh) {
  const reload = useRef(refresh);
  reload.current = refresh;
  const [filter, setFilter] = useState(NotificationFilter.Unread);
  const [depth, setDepth] = useState(1);
  const [extra, update] = useState(null);
  const [error, fail] = useState(null);
  const unread = Object.values(first.unread).reduce(
    (sum, count) => sum + count,
    0,
  );
  const unfiltered = filter === NotificationFilter.All || !first.total;
  const base = unfiltered
    ? { ...first, depth: 1 }
    : filter === NotificationFilter.Unread && unread === 0
      ? { items: [], total: 0, depth: 1 }
      : null;
  const page =
    extra?.filter === filter && extra.revision === first.revision
      ? extra
      : base;
  const hasMore = !!page && page.items.length < page.total;
  const pending = !page || (hasMore && page.depth < depth);

  useEffect(() => {
    if (!pending || error) return;
    const controller = new AbortController();
    const { signal } = controller;
    const read = (path) => api(path, undefined, { signal, passive: true });
    async function fetchPage() {
      const next = await notificationPage(
        read,
        filter,
        page?.items.length ?? 0,
      );
      if (signal.aborted) return;
      // Only append to the same snapshot. Refresh the visible pages after a change.
      if (next.revision !== first.revision) {
        reload.current();
        throw new Error();
      }
      update({
        ...next,
        filter,
        depth: (page?.depth ?? 0) + 1,
        items: [...(page?.items ?? []), ...next.items],
      });
    }
    fetchPage().catch((e) => {
      if (!signal.aborted) fail(e);
    });
    return () => controller.abort();
  }, [filter, first.revision, page?.depth, pending, error, api]);
  useEffect(() => fail(null), [first.revision]);

  function select(value) {
    if (value === filter) return;
    setFilter(value);
    setDepth(1);
    update(null);
    fail(null);
  }
  function more() {
    if (error) {
      fail(null);
    } else setDepth((n) => n + 1);
  }
  return {
    filter,
    limit: depth * 10,
    select,
    items: page?.items ?? [],
    more,
    hasMore,
    loading: pending && !error,
    error,
  };
}
