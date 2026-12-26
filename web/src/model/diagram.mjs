import { Graph, layout } from "@dagrejs/dagre";

import { ResourceKind } from "#model/resources";

const width = 188;
const height = 78;

// Only a change in topology should undo a user's pan or zoom.
export function buildDiagram(topology) {
  const graph = new Graph();
  const entries = JSON.parse(topology);
  const ids = new Map(entries.map(([name], i) => [name, String(i)]));
  const links = entries.reduce(
    (sum, [, deps]) => sum + deps.filter((dep) => ids.has(dep)).length,
    0,
  );
  graph.setGraph({
    rankdir: "LR",
    ranksep: Math.min(232, 128 + links * 4),
    nodesep: 24,
    marginx: 6,
    marginy: 6,
  });
  graph.setDefaultEdgeLabel(() => ({}));
  for (const id of ids.values()) graph.setNode(id, { width, height });
  for (const [name, dependencies] of entries) {
    for (const dep of dependencies) {
      if (ids.has(dep)) graph.setEdge(ids.get(name), ids.get(dep));
    }
  }
  // A hard dependency takes precedence. A reciprocal soft link needs only one edge.
  for (const [name, , related = []] of entries) {
    const source = ids.get(name);
    for (const other of related) {
      const target = ids.get(other);
      if (
        target &&
        target !== source &&
        !graph.hasEdge(source, target) &&
        !graph.hasEdge(target, source)
      )
        graph.setEdge(source, target, { soft: true });
    }
  }
  layout(graph);
  // Only hard dependencies within the same family determine columns.
  // Consumers sit farther from the center on either side.
  const ranks = new Map();
  function rank(name) {
    if (ranks.has(name)) return ranks.get(name);
    const [, deps, , kind] = entries[Number(ids.get(name))];
    ranks.set(name, 0);
    let depth = 0;
    for (const dep of deps) {
      if (ids.has(dep) && entries[Number(ids.get(dep))][3] === kind)
        depth = Math.max(depth, rank(dep) + 1);
    }
    ranks.set(name, depth);
    return depth;
  }
  const columns = new Map();
  for (const [name, , , kind] of entries) {
    const col = kind === ResourceKind.Docker ? 1 + rank(name) : -rank(name);
    if (!columns.has(col)) columns.set(col, []);
    columns.get(col).push(ids.get(name));
  }
  const left = columns.size ? Math.min(...columns.keys()) : 0;
  const count = Math.max(
    1,
    ...Array.from(columns.values(), (list) => list.length),
  );
  const positions = new Map();
  for (const [col, list] of columns) {
    list.sort((a, b) => graph.node(a).y - graph.node(b).y);
    list.forEach((id, i) =>
      positions.set(id, {
        x: 6 + (col - left) * (width + graph.graph().ranksep),
        y: 6 + (i + (count - list.length) / 2) * (height + 24),
      }),
    );
  }
  return {
    height: count * (height + 24) - 12,
    nodes: entries.map(([name]) => {
      const id = ids.get(name);

      return {
        id,
        name,
        type: "resource",
        position: positions.get(id),
        width,
        height,
        // Fixed-size cards keep their measured handle positions across status updates.
        measured: { width, height },
        incoming: [
          ...new Set(
            graph
              .inEdges(id)
              .map(({ v }) =>
                positions.get(v).x >= positions.get(id).x ? "Right" : "Left",
              ),
          ),
        ],
        outgoing: [
          ...new Set(
            graph
              .outEdges(id)
              .map(({ w }) =>
                positions.get(id).x > positions.get(w).x ? "Left" : "Right",
              ),
          ),
        ],
      };
    }),
    edges: graph.edges().map(({ v, w }) => ({
      id: v + "-" + w,
      sourceHandle:
        positions.get(v).x > positions.get(w).x ? "outLeft" : "outRight",
      targetHandle:
        positions.get(v).x >= positions.get(w).x ? "inRight" : "inLeft",
      source: v,
      target: w,
      ...(graph.edge(v, w).soft ? { soft: true } : {}),
    })),
  };
}
