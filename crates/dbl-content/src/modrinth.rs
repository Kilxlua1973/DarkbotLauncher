//! The official Modrinth server: search, versions, and whose file this is. Without an account; only
//! what is needed for the answer is sent (search words, Minecraft version, checksums of files).

use std::collections::HashMap;

use dbl_download::Downloader;
use reqwest::{Client, RequestBuilder, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::{clean, ContentError, ContentResult};

const API: &str = "https://api.modrinth.com/v2/";
/// An answer is never larger; a wrong one must not fill the memory.
const MAX_ANSWER: usize = 24 * 1024 * 1024;
/// Checksums or ids in one request.
const CHUNK: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Project {
    Mod,
    Modpack,
    ResourcePack,
    Shader,
    DataPack,
}

impl Project {
    fn name(self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::Modpack => "modpack",
            Self::ResourcePack => "resourcepack",
            Self::Shader => "shader",
            Self::DataPack => "datapack",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Relevance,
    Downloads,
    Follows,
    Newest,
    Updated,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    pub kind: Project,
    #[serde(default)]
    pub text: String,
    /// One of these loaders (as Modrinth names them).
    #[serde(default)]
    pub loaders: Vec<String>,
    /// One of these Minecraft versions.
    #[serde(default)]
    pub versions: Vec<String>,
    /// All of these categories.
    #[serde(default)]
    pub categories: Vec<String>,
    /// `client` or `server`: works there.
    #[serde(default)]
    pub side: Option<String>,
    #[serde(default)]
    pub sort: Sort,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub hits: Vec<Hit>,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub categories: Vec<String>,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub follows: u64,
    pub updated: String,
}

#[derive(Deserialize)]
struct RawPage {
    hits: Vec<RawHit>,
    total_hits: u32,
}

#[derive(Deserialize)]
struct RawHit {
    project_id: String,
    #[serde(default)]
    slug: Option<String>,
    title: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    display_categories: Option<Vec<String>>,
    #[serde(default)]
    icon_url: Option<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    follows: u64,
    #[serde(default)]
    date_modified: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub version_number: String,
    #[serde(default)]
    pub name: String,
    /// `release`, `beta` or `alpha`
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub date_published: String,
    #[serde(default)]
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VersionFile {
    pub hashes: Hashes,
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Hashes {
    #[serde(default)]
    pub sha1: Option<String>,
    pub sha512: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Dependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    /// `required`, `optional`, `incompatible` or `embedded`
    pub dependency_type: String,
}

impl Version {
    /// The file to install: the main one.
    pub fn file(&self) -> Option<&VersionFile> {
        self.files.iter().find(|f| f.primary).or_else(|| self.files.first())
    }
}

/// What the window shows of a project.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub icon_url: Option<String>,
}

#[derive(Deserialize)]
struct RawProject {
    id: String,
    #[serde(default)]
    slug: Option<String>,
    title: String,
    #[serde(default)]
    icon_url: Option<String>,
}

/// The loaders whose files a profile can use, as Modrinth names them. `loader` as in `instance.json`.
pub fn loader_names(loader: &str, minecraft: &str) -> &'static [&'static str] {
    match loader {
        "fabric" => &["fabric"],
        "legacy-fabric" => &["legacy-fabric"],
        "quilt" => &["quilt", "fabric"],
        "forge" => &["forge"],
        // NeoForge began as a copy of Forge for this one version.
        "neo-forge" if minecraft == "1.20.1" => &["neoforge", "forge"],
        "neo-forge" => &["neoforge"],
        _ => &[],
    }
}

/// Pictures only from Modrinth's own server (the window loads nothing else).
fn icon(url: Option<String>) -> Option<String> {
    url.filter(|u| u.starts_with("https://cdn.modrinth.com/"))
}

/// Ids, slugs, versions, categories: nothing that could change the meaning of the request.
fn is_word(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || "!@$()`.+,_-' ".contains(c))
}

pub struct Modrinth {
    http: Client,
    base: Url,
}

impl Modrinth {
    pub fn new() -> ContentResult<Self> {
        let http = Downloader::client_for_hosts(&["modrinth.com"]).map_err(|e| ContentError::Network(e.to_string()))?;
        Self::with(http, API)
    }

    /// With another server, for tests.
    pub fn with(http: Client, base: &str) -> ContentResult<Self> {
        Ok(Self { http, base: Url::parse(base).map_err(|e| ContentError::Response(e.to_string()))? })
    }

    fn url(&self, path: &[&str], query: &[(&str, String)]) -> ContentResult<Url> {
        let mut url = self.base.clone();
        if let Ok(mut p) = url.path_segments_mut() {
            p.pop_if_empty().extend(path);
        }
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    async fn ask<T: DeserializeOwned>(&self, request: RequestBuilder) -> ContentResult<T> {
        let net = |e: reqwest::Error| ContentError::Network(e.without_url().to_string());
        let mut answer = request.send().await.map_err(net)?;
        match answer.status() {
            s if s.is_success() => {}
            StatusCode::NOT_FOUND => return Err(ContentError::Unknown),
            StatusCode::TOO_MANY_REQUESTS => return Err(ContentError::Limited),
            s => return Err(ContentError::Down(s.as_u16())),
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = answer.chunk().await.map_err(net)? {
            if bytes.len() + chunk.len() > MAX_ANSWER {
                return Err(ContentError::Response("zu groß".into()));
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|e| ContentError::Response(e.to_string()))
    }

    pub async fn search(&self, q: &Query) -> ContentResult<Page> {
        let mut facets = vec![vec![format!("project_type:{}", q.kind.name())]];
        let any = |key: &str, list: &[String]| {
            list.iter().filter(|v| is_word(v)).map(|v| format!("{key}:{v}")).collect::<Vec<_>>()
        };
        facets.push(any("categories", &q.loaders));
        facets.push(any("versions", &q.versions));
        facets.extend(q.categories.iter().map(|c| any("categories", std::slice::from_ref(c))));
        if let Some(side) = q.side.as_deref().filter(|s| matches!(*s, "client" | "server")) {
            facets.push(vec![format!("{side}_side:required"), format!("{side}_side:optional")]);
        }
        facets.retain(|f| !f.is_empty());
        let sort = match q.sort {
            Sort::Relevance => "relevance",
            Sort::Downloads => "downloads",
            Sort::Follows => "follows",
            Sort::Newest => "newest",
            Sort::Updated => "updated",
        };
        let facets = serde_json::to_string(&facets).map_err(|e| ContentError::Response(e.to_string()))?;
        let mut query = vec![
            ("facets", facets),
            ("index", sort.to_string()),
            ("offset", q.offset.min(100_000).to_string()),
            ("limit", q.limit.clamp(1, 50).to_string()),
        ];
        let text: String = q.text.trim().chars().take(200).collect();
        if !text.is_empty() {
            query.push(("query", text));
        }
        let page: RawPage = self.ask(self.http.get(self.url(&["search"], &query)?)).await?;
        let hits = page.hits.into_iter().map(|h| Hit {
            slug: h.slug.filter(|s| is_word(s)).unwrap_or_else(|| h.project_id.clone()),
            project_id: h.project_id,
            title: clean(&h.title, 100),
            author: clean(&h.author, 60),
            description: clean(&h.description, 300),
            categories: h.display_categories.unwrap_or_default(),
            icon_url: icon(h.icon_url),
            downloads: h.downloads,
            follows: h.follows,
            updated: h.date_modified,
        });
        Ok(Page { hits: hits.collect(), total: page.total_hits })
    }

    /// Versions of a project, newest first; only those for one of the loaders and Minecraft versions
    /// (an empty list: any).
    pub async fn versions(&self, project: &str, loaders: &[&str], minecraft: &[&str]) -> ContentResult<Vec<Version>> {
        if !is_word(project) {
            return Err(ContentError::Unknown);
        }
        let list = |l: &[&str]| serde_json::to_string(l).unwrap_or_default();
        let mut query = Vec::new();
        for (key, values) in [("loaders", loaders), ("game_versions", minecraft)] {
            if !values.is_empty() {
                query.push((key, list(values)));
            }
        }
        let mut found: Vec<Version> =
            self.ask(self.http.get(self.url(&["project", project, "version"], &query)?)).await?;
        // ISO dates sort like text.
        found.sort_by(|a, b| b.date_published.cmp(&a.date_published));
        Ok(found)
    }

    pub async fn version(&self, id: &str) -> ContentResult<Version> {
        if !is_word(id) {
            return Err(ContentError::Unknown);
        }
        self.ask(self.http.get(self.url(&["version", id], &[])?)).await
    }

    /// Titles and pictures. Projects that are gone are missing in the answer.
    pub async fn projects(&self, ids: &[String]) -> ContentResult<Vec<ProjectInfo>> {
        let mut out = Vec::new();
        for ids in ids.chunks(CHUNK) {
            let ids: Vec<&String> = ids.iter().filter(|i| is_word(i)).collect();
            let query = [("ids", serde_json::to_string(&ids).unwrap_or_default())];
            let found: Vec<RawProject> = self.ask(self.http.get(self.url(&["projects"], &query)?)).await?;
            out.extend(found.into_iter().map(|p| ProjectInfo {
                slug: p.slug.unwrap_or_else(|| p.id.clone()),
                project_id: p.id,
                title: clean(&p.title, 100),
                icon_url: icon(p.icon_url),
            }));
        }
        Ok(out)
    }

    /// Whose files are these? By SHA-512; unknown ones are missing in the answer.
    pub async fn by_hash(&self, hashes: &[String]) -> ContentResult<HashMap<String, Version>> {
        self.about_files(&["version_files"], hashes, serde_json::json!({})).await
    }

    /// The newest fitting version for each of these files.
    /// `finished`: no test versions.
    pub async fn updates(
        &self,
        hashes: &[String],
        loaders: &[&str],
        minecraft: &str,
        finished: bool,
    ) -> ContentResult<HashMap<String, Version>> {
        let mut filter = serde_json::json!({ "game_versions": [minecraft] });
        if !loaders.is_empty() {
            filter["loaders"] = serde_json::json!(loaders);
        }
        if finished {
            filter["version_types"] = serde_json::json!(["release"]);
        }
        self.about_files(&["version_files", "update"], hashes, filter).await
    }

    async fn about_files(
        &self,
        path: &[&str],
        hashes: &[String],
        more: serde_json::Value,
    ) -> ContentResult<HashMap<String, Version>> {
        let mut out = HashMap::new();
        for hashes in hashes.chunks(CHUNK) {
            let mut body = more.clone();
            body["hashes"] = serde_json::json!(hashes);
            body["algorithm"] = "sha512".into();
            let found: HashMap<String, Version> = self.ask(self.http.post(self.url(path, &[])?).json(&body)).await?;
            out.extend(found);
        }
        Ok(out)
    }
}
