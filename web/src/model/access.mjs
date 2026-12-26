import { GrantKey } from "#model/accessTypes";

export const Permission = Object.freeze({
  Inherit: "",
  Allow: GrantKey.Allow,
  Deny: GrantKey.Deny,
});

export function permissionFor(rule, action) {
  if (rule.deny?.includes(action)) return Permission.Deny;
  if (rule.allow?.includes(action)) return Permission.Allow;
  return Permission.Inherit;
}

function unique(items) {
  const choices = new Map();
  for (const { id, name } of items) {
    if (id && !choices.has(id)) choices.set(id, { id, name: name || id });
  }
  return [...choices.values()];
}

// Use only the visible snapshots. Never switch a running profile to populate choices.
export function accessChoices(entries, scope) {
  const workspaces = entries.filter((e) => !e.organization_id);
  const selected = workspaces.filter(
    (e) =>
      !scope.workspace || scope.workspace === "*" || scope.workspace === e.id,
  );
  const services = selected.flatMap((e) => e.services || []);
  const resources = services.filter(
    (s) =>
      !scope.resource || scope.resource === "*" || scope.resource === s.name,
  );
  return {
    workspace: unique(workspaces),
    profile: unique(
      selected.flatMap((e) => [
        ...(e.data?.profiles || []),
        { id: e.data?.profile },
      ]),
    ),
    resource: unique(services.map((s) => ({ id: s.name, name: s.title }))),
    tasks: unique(resources.flatMap((s) => s.actions || [])),
  };
}

export function setPermission(rule, action, mode) {
  const next = { ...rule };
  for (const key of [Permission.Allow, Permission.Deny]) {
    next[key] = (rule[key] || []).filter((id) => id !== action);
    if (key === mode) next[key].push(action);
  }
  return next;
}
