// The runtime wire format uses a host -> container pair, or a network followed by IPs.
export function splitMapping(kind, line) {
  if (kind === "networks") {
    const [network, ...addresses] = line.trim().split(/\s+/);
    return [[network], addresses];
  }
  const separator = line.indexOf(" -> ");
  if (separator < 0) return kind === "ports" ? [[], [line]] : [[line], []];
  const left = line.slice(0, separator);
  return [
    kind === "ports" ? left.split(", ") : [left],
    [line.slice(separator + 4)],
  ];
}
