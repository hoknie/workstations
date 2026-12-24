import { Graph, layout } from "@dagrejs/dagre";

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
  return {
    height: graph.graph().height,
    nodes: entries.map(([name]) => {
      const id = ids.get(name);
      const { x, y } = graph.node(id);
      return {
        id,
        name,
        type: "resource",
        position: { x: x - width / 2, y: y - height / 2 },
        width,
        height,
        // Fixed-size cards keep their measured handle positions across status updates.
        measured: { width, height },
        incoming: graph.inEdges(id).length > 0,
        outgoing: graph.outEdges(id).length > 0,
      };
    }),
    edges: graph.edges().map(({ v, w }) => ({
      id: v + "-" + w,
      source: v,
      target: w,
      ...(graph.edge(v, w).soft ? { soft: true } : {}),
    })),
  };
}
