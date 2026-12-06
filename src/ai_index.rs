//! Scoring for the AI-Native Organization Index.
//!
//! A port of `src/ai-index-score.ts`. Both are held to `data/ai-native-index.cases.json`,
//! so a change to one must be made in the other.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct Definition {
    version: String,
    level_zero: String,
    layers: Vec<Layer>,
    scales: BTreeMap<String, Vec<String>>,
    sub_indices: Vec<SubIndex>,
}

#[derive(Deserialize)]
struct Layer {
    id: String,
    level_name: String,
}

#[derive(Deserialize)]
struct SubIndex {
    id: String,
    scale: String,
    pass: i64,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    layer: String,
    stage: i64,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Answers {
    /// Rollout stage, 1 to 4. It decides which statements are due now. Defaults to 1.
    pub stage: i64,
    /// Rating per statement ID, counted from 0 on that statement's scale. Unrated statements count as not yet.
    pub values: BTreeMap<String, f64>,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct Report {
    version: String,
    stage: i64,
    answered: usize,
    total: usize,
    complete: bool,
    level: usize,
    level_name: String,
    overall: usize,
    sub_indices: Vec<SubScore>,
    layers: Vec<LayerState>,
    on_track: bool,
    next: Vec<String>,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct SubScore {
    id: String,
    score: usize,
    answered: usize,
    total: usize,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct LayerState {
    id: String,
    passed: bool,
    failing: Vec<String>,
}

impl Definition {
    pub fn score(&self, answers: &Answers) -> Report {
        let stage = answers.stage.clamp(1, 4);
        let mut passing = BTreeSet::new();
        let mut order = Vec::new();
        let mut answered = 0;
        let mut sub_indices = Vec::new();
        for sub in &self.sub_indices {
            let max = self.scales[&sub.scale].len() as i64 - 1;
            let mut sixths = 0;
            let mut rated = 0;
            for item in &sub.items {
                order.push(item);
                let Some(&value) = answers.values.get(&item.id) else {
                    continue;
                };
                if value.fract() != 0.0 || value < 0.0 || value > max as f64 {
                    continue;
                }
                let value = value as i64;
                rated += 1;
                sixths += value * 6 / max;
                if value >= sub.pass {
                    passing.insert(item.id.as_str());
                }
            }
            answered += rated;
            let count = sub.items.len();
            // Mean of value / max over all statements, as 0 to 100, rounded half up in integers.
            let score = (200 * sixths as usize + 6 * count) / (12 * count);
            sub_indices.push(SubScore {
                id: sub.id.clone(),
                score,
                answered: rated,
                total: count,
            });
        }
        let layers: Vec<LayerState> = self
            .layers
            .iter()
            .map(|layer| {
                let failing: Vec<String> = order
                    .iter()
                    .filter(|item| item.layer == layer.id && !passing.contains(item.id.as_str()))
                    .map(|item| item.id.clone())
                    .collect();
                LayerState {
                    id: layer.id.clone(),
                    passed: failing.is_empty(),
                    failing,
                }
            })
            .collect();
        let level = layers
            .iter()
            .position(|layer| !layer.passed)
            .unwrap_or(layers.len());
        let next = self
            .layers
            .iter()
            .flat_map(|layer| {
                let mut due: Vec<_> = order
                    .iter()
                    .filter(|item| {
                        item.layer == layer.id
                            && item.stage <= stage
                            && !passing.contains(item.id.as_str())
                    })
                    .collect();
                due.sort_by_key(|item| item.stage);
                due.into_iter().map(|item| item.id.clone())
            })
            .collect::<Vec<_>>();
        // The index number is the level plus the share of the next layer already passed, as 0 to 100
        // rounded half up in integers. Work on a later layer cannot raise it.
        let (size, done) = match layers.get(level) {
            Some(open) => {
                let size = order.iter().filter(|item| item.layer == open.id).count();
                (size, size - open.failing.len())
            }
            None => (1, 0),
        };
        let overall =
            (200 * (level * size + done) + layers.len() * size) / (2 * layers.len() * size);
        Report {
            version: self.version.clone(),
            stage,
            answered,
            total: order.len(),
            complete: answered == order.len(),
            level,
            level_name: match level {
                0 => self.level_zero.clone(),
                _ => self.layers[level - 1].level_name.clone(),
            },
            overall,
            sub_indices,
            layers,
            on_track: next.is_empty(),
            next,
        }
    }
}
