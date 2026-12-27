export const emptyPage = { items: [], total: 0, unread: {}, revision: "" };

export async function notificationPage(read, filter, offset = 0) {
  const page = await read("/notifications/page/" + filter + "/" + offset);
  if (
    !Array.isArray(page?.items) ||
    !Number.isSafeInteger(page.total) ||
    !page.unread ||
    typeof page.revision !== "string"
  )
    throw new Error();
  return page;
}
