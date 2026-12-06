// Pure scoring for the AI-Native Organization Index. No DOM and no imports, so the
// browser, the Node checks and the Rust port (src/ai_index.rs) can be held to the
// same cases in data/ai-native-index.cases.json.

export type IndexItem = { id: string; layer: string; stage: number };
export type SubIndex = { id: string; scale: string; pass: number; items: IndexItem[] };
export type IndexDefinition = {
  version: string;
  level_zero: string;
  layers: { id: string; level_name: string }[];
  scales: Record<string, string[]>;
  sub_indices: SubIndex[];
};
export type Answers = { stage?: number; values?: Record<string, unknown> };
export type Report = {
  version: string;
  stage: number;
  answered: number;
  total: number;
  complete: boolean;
  level: number;
  level_name: string;
  overall: number;
  sub_indices: { id: string; score: number; answered: number; total: number }[];
  layers: { id: string; passed: boolean; failing: string[] }[];
  on_track: boolean;
  next: string[];
};

export function score(definition: IndexDefinition, answers: Answers): Report {
  const stage = Number.isInteger(answers.stage) ? Math.min(Math.max(answers.stage as number, 1), 4) : 1;
  const values = answers.values ?? {};
  const passing = new Set<string>();
  const order: IndexItem[] = [];
  let answered = 0;
  const subIndices = definition.sub_indices.map((sub) => {
    const max = definition.scales[sub.scale].length - 1;
    let sixths = 0;
    let rated = 0;
    for (const item of sub.items) {
      order.push(item);
      const value = values[item.id];
      if (typeof value !== 'number' || !Number.isInteger(value) || value < 0 || value > max) continue;
      rated += 1;
      sixths += (value * 6) / max;
      if (value >= sub.pass) passing.add(item.id);
    }
    answered += rated;
    const count = sub.items.length;
    // Mean of value / max over all statements, as 0 to 100, rounded half up in integers.
    const points = Math.floor((200 * sixths + 6 * count) / (12 * count));
    return { id: sub.id, score: points, answered: rated, total: count };
  });
  const layers = definition.layers.map((layer) => {
    const failing = order.filter((item) => item.layer === layer.id && !passing.has(item.id)).map((item) => item.id);
    return { id: layer.id, passed: failing.length === 0, failing };
  });
  const firstOpen = layers.findIndex((layer) => !layer.passed);
  const level = firstOpen === -1 ? layers.length : firstOpen;
  const next = definition.layers.flatMap((layer) => order
    .filter((item) => item.layer === layer.id && item.stage <= stage && !passing.has(item.id))
    .sort((a, b) => a.stage - b.stage)
    .map((item) => item.id));
  // The index number is the level plus the share of the next layer already passed, as 0 to 100
  // rounded half up in integers. Work on a later layer cannot raise it.
  const open = layers[level];
  const size = open ? order.filter((item) => item.layer === open.id).length : 1;
  const done = open ? size - open.failing.length : 0;
  const overall = Math.floor((200 * (level * size + done) + layers.length * size) / (2 * layers.length * size));
  return {
    version: definition.version,
    stage,
    answered,
    total: order.length,
    complete: answered === order.length,
    level,
    level_name: level === 0 ? definition.level_zero : definition.layers[level - 1].level_name,
    overall,
    sub_indices: subIndices,
    layers,
    on_track: next.length === 0,
    next,
  };
}
