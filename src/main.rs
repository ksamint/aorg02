mod ai_index;

use std::{net::Ipv4Addr, sync::Arc};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use rmcp::{
    ErrorData, ServerHandler, ServiceExt,
    handler::server::wrapper::Parameters,
    model::{ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const PAGE_SIZE: usize = 25;
const TEXT_SIZE: usize = 8_000;

#[derive(Serialize)]
struct Playbook {
    id: String,
    title: String,
    #[serde(skip)]
    text: String,
}

struct Catalog {
    playbooks: Vec<Playbook>,
    sources: Vec<Value>,
    index: ai_index::Definition,
    index_json: Value,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(default)]
struct SourceQuery {
    /// Case-insensitive title or URL substring.
    q: String,
    /// Zero-based result offset.
    offset: usize,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(default)]
struct TextQuery {
    /// Zero-based Unicode character offset.
    offset: usize,
}

#[derive(Deserialize, JsonSchema)]
struct ReadPlaybook {
    /// ID returned by list_playbooks.
    id: String,
    #[serde(default)]
    offset: usize,
}

impl Catalog {
    fn load() -> Result<Self, serde_json::Error> {
        let document = Html::parse_document(include_str!("../public/index.html"));
        let views = Selector::parse("section.view[id][data-label]").expect("static selector");
        let playbooks = document
            .select(&views)
            .map(|view| Playbook {
                id: view.attr("id").unwrap().into(),
                title: view.attr("data-label").unwrap().into(),
                text: view
                    .text()
                    .flat_map(str::split_whitespace)
                    .collect::<Vec<_>>()
                    .join(" "),
            })
            .collect();
        let index = include_str!("../data/ai-native-index.json");
        Ok(Self {
            playbooks,
            sources: serde_json::from_str(include_str!("../sources/index.json"))?,
            index: serde_json::from_str(index)?,
            index_json: serde_json::from_str(index)?,
        })
    }

    fn read(&self, id: &str, offset: usize) -> Option<Value> {
        let view = self.playbooks.iter().find(|view| view.id == id)?;
        let mut chars = view.text.chars().skip(offset);
        let text: String = chars.by_ref().take(TEXT_SIZE).collect();
        let next_offset = chars.next().map(|_| offset + TEXT_SIZE);
        Some(
            json!({ "id": id, "title": view.title, "offset": offset, "next_offset": next_offset, "text": text }),
        )
    }

    fn search(&self, query: SourceQuery) -> Value {
        let term = query.q.trim().to_lowercase();
        let matches = self.sources.iter().filter(|source| {
            ["title", "url"].into_iter().any(|key| {
                source[key]
                    .as_str()
                    .is_some_and(|value| value.to_lowercase().contains(&term))
            })
        });
        let total = matches.clone().count();
        let items: Vec<_> = matches.skip(query.offset).take(PAGE_SIZE).collect();
        let end = query.offset.saturating_add(items.len());
        json!({ "total": total, "next_offset": (end < total).then_some(end), "items": items })
    }
}

#[derive(Clone)]
struct PlaybookMcp(Arc<Catalog>);

#[tool_router]
impl PlaybookMcp {
    #[tool(description = "List the collection views and their playbook IDs.")]
    async fn list_playbooks(&self) -> rmcp::Json<Value> {
        rmcp::Json(json!({ "playbooks": self.0.playbooks }))
    }

    #[tool(
        description = "Read collection text by view ID. Continue with next_offset when present."
    )]
    async fn read_playbook(
        &self,
        Parameters(request): Parameters<ReadPlaybook>,
    ) -> Result<rmcp::Json<Value>, ErrorData> {
        self.0
            .read(&request.id, request.offset)
            .map(rmcp::Json)
            .ok_or_else(|| ErrorData::invalid_params("Unknown playbook ID", None))
    }

    #[tool(
        description = "Search cited sources by title or URL. Returns up to 25 sources with titles and URLs."
    )]
    async fn search_sources(
        &self,
        Parameters(query): Parameters<SourceQuery>,
    ) -> rmcp::Json<Value> {
        rmcp::Json(self.0.search(query))
    }

    #[tool(
        description = "Read the AI-Native Organization Index: stages, layers, scales and every statement with its ID."
    )]
    async fn get_index(&self) -> rmcp::Json<Value> {
        let mut index = self.0.index_json.clone();
        if let Some(fields) = index.as_object_mut() {
            fields.remove("ui");
            fields.remove("translations");
        }
        rmcp::Json(index)
    }

    #[tool(
        description = "Score one organization on the AI-Native Organization Index. Pass the rollout stage and a rating per statement ID from get_index."
    )]
    async fn score_index(
        &self,
        Parameters(answers): Parameters<ai_index::Answers>,
    ) -> rmcp::Json<Value> {
        rmcp::Json(json!(self.0.index.score(&answers)))
    }
}

#[tool_handler]
impl ServerHandler for PlaybookMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }
}

fn api(catalog: Arc<Catalog>) -> Router {
    Router::new()
        .route("/health", get(|| async { Json(json!({ "status": "ok" })) }))
        .route(
            "/api/playbooks",
            get(|State(data): State<Arc<Catalog>>| async move { Json(json!(data.playbooks)) }),
        )
        .route(
            "/api/playbooks/{id}",
            get(
                |State(data): State<Arc<Catalog>>,
                 Path(id): Path<String>,
                 Query(query): Query<TextQuery>| async move {
                    data.read(&id, query.offset)
                        .map(Json)
                        .ok_or(StatusCode::NOT_FOUND)
                },
            ),
        )
        .route(
            "/api/sources",
            get(
                |State(data): State<Arc<Catalog>>, Query(query): Query<SourceQuery>| async move {
                    Json(data.search(query))
                },
            ),
        )
        .route(
            "/api/index",
            get(|State(data): State<Arc<Catalog>>| async move { Json(data.index_json.clone()) }),
        )
        .route(
            "/api/index/score",
            post(
                |State(data): State<Arc<Catalog>>, Json(answers): Json<ai_index::Answers>| async move {
                    Json(json!(data.index.score(&answers)))
                },
            ),
        )
        .with_state(catalog)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Arc::new(Catalog::load()?);
    match std::env::args().nth(1).as_deref() {
        Some("mcp") => {
            PlaybookMcp(catalog)
                .serve(rmcp::transport::stdio())
                .await?
                .waiting()
                .await?;
        }
        Some("api") => {
            let port = std::env::var("AORG_API_PORT")
                .unwrap_or_else(|_| "4174".into())
                .parse::<u16>()?;
            let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
            eprintln!(
                "Playbook API listening at http://{}",
                listener.local_addr()?
            );
            axum::serve(listener, api(catalog)).await?;
        }
        _ => return Err("usage: aorg api | aorg mcp".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_lists_views_and_pages_text() {
        let catalog = Catalog::load().unwrap();
        assert_eq!(catalog.playbooks.len(), 7);
        assert!(catalog.read("missing", 0).is_none());
        let first = catalog.read("org", 0).unwrap();
        assert_eq!(first["next_offset"], TEXT_SIZE);
        assert_eq!(first["text"].as_str().unwrap().chars().count(), TEXT_SIZE);
        assert_ne!(
            first["text"],
            catalog.read("org", TEXT_SIZE).unwrap()["text"]
        );
    }

    #[test]
    fn source_search_paginates_and_matches_case_insensitively() {
        let catalog = Catalog::load().unwrap();
        let page = catalog.search(SourceQuery::default());
        assert_eq!(page["total"], catalog.sources.len());
        assert_eq!(page["next_offset"], PAGE_SIZE);
        let arxiv = catalog.search(SourceQuery {
            q: " ArXiv ".into(),
            offset: 0,
        });
        assert!(arxiv["total"].as_u64().unwrap() > 0);
        let past_end = catalog.search(SourceQuery {
            q: "".into(),
            offset: usize::MAX,
        });
        assert_eq!(past_end["items"], json!([]));
        assert_eq!(past_end["next_offset"], Value::Null);
    }

    #[test]
    fn index_scoring_matches_the_shared_cases() {
        #[derive(Deserialize)]
        struct Case {
            name: String,
            answers: ai_index::Answers,
            expect: ai_index::Report,
        }
        let catalog = Catalog::load().unwrap();
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../data/ai-native-index.cases.json")).unwrap();
        assert!(cases.len() >= 6);
        for case in cases {
            assert_eq!(
                catalog.index.score(&case.answers),
                case.expect,
                "{}",
                case.name
            );
        }
        assert_eq!(catalog.read("index", 0).unwrap()["title"], "Index");
    }
}
