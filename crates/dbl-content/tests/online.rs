//! Search and planning against a server that answers like Modrinth.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;

use dbl_content::modrinth::{loader_names, Modrinth, Project, Query, Sort, Version};
use dbl_content::plan::{plan, Fit, Wanted};
use serde_json::{json, Value};
use wiremock::matchers::{body_partial_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn version(project: &str, id: &str, kind: &str, date: &str, needs: Value) -> Value {
    json!({ "id": id, "project_id": project, "version_number": format!("{id}-nr"), "version_type": kind, "date_published": date,
            "loaders": ["fabric"], "game_versions": ["1.21.10"], "dependencies": needs,
            "files": [{ "hashes": { "sha1": "a".repeat(40), "sha512": "c".repeat(128) }, "filename": format!("{project}-{id}.jar"),
                        "url": format!("https://cdn.modrinth.com/data/{project}/{id}.jar"), "primary": true, "size": 5 }] })
}

fn needs(project: &str) -> Value {
    json!({ "project_id": project, "version_id": null, "dependency_type": "required" })
}

async fn api(s: &MockServer) -> Modrinth {
    Modrinth::with(reqwest::Client::new(), &s.uri()).unwrap()
}

async fn versions(s: &MockServer, project: &str, list: Value) {
    Mock::given(method("GET"))
        .and(path(format!("/project/{project}/version")))
        .and(query_param("loaders", r#"["fabric"]"#))
        .and(query_param("game_versions", r#"["1.21.10"]"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(list))
        .mount(s)
        .await;
}

const FIT: Fit = Fit { loaders: &["fabric"], minecraft: "1.21.10" };

fn want(project: &str) -> Wanted {
    Wanted { project: project.into(), version: None, optional: false }
}

#[test]
fn a_version_fits_by_minecraft_and_loader() {
    let v: Version = serde_json::from_value(version("menu", "m1", "release", "2026-01-01", json!([]))).unwrap();
    let fits = |loaders: &[&str], minecraft: &str| Fit { loaders, minecraft }.takes(&v);
    assert!(FIT.takes(&v));
    // Quilt also loads what is for Fabric; packs do not ask for a loader.
    assert!(fits(loader_names("quilt", "1.21.10"), "1.21.10") && fits(&[], "1.21.10"));
    assert!(!fits(&["forge"], "1.21.10") && !fits(&["fabric"], "1.21.1"));
}

#[tokio::test]
async fn everything_a_mod_needs_comes_along_once() {
    let s = MockServer::start().await;
    // A finished version goes before a newer test version.
    versions(
        &s,
        "menu",
        json!([
            version(
                "menu",
                "m1",
                "release",
                "2026-01-01",
                json!([needs("api"), needs("text"), { "project_id": "zier", "dependency_type": "optional" }])
            ),
            version("menu", "m2", "beta", "2026-02-01", json!([])),
        ]),
    )
    .await;
    // Both need the same, and one of them the first one again: no endless circle.
    versions(&s, "api", json!([version("api", "a1", "release", "2026-01-01", json!([needs("menu")]))])).await;
    versions(&s, "text", json!([version("text", "t1", "beta", "2026-01-01", json!([needs("api"), needs("weg")]))]))
        .await;
    versions(&s, "weg", json!([])).await;

    let p = plan(&api(&s).await, FIT, &[want("menu")], &BTreeSet::new()).await.unwrap();
    let short: Vec<_> =
        p.files.iter().map(|f| (f.project.as_str(), f.version.as_str(), f.needed_by.as_deref())).collect();
    assert_eq!(short, [("menu", "m1", None), ("api", "a1", Some("menu")), ("text", "t1", Some("menu"))]);
    assert_eq!(p.impossible, ["weg"]);

    // What is there already is not loaded again, only what the player asks for.
    let there = BTreeSet::from(["api".to_string(), "menu".into(), "weg".into()]);
    let p = plan(&api(&s).await, FIT, &[want("menu")], &there).await.unwrap();
    assert_eq!(p.files.iter().map(|f| f.project.as_str()).collect::<Vec<_>>(), ["menu", "text"]);
    assert!(p.impossible.is_empty());
}

#[tokio::test]
async fn an_optional_mod_that_would_lack_something_stays_out() {
    let s = MockServer::start().await;
    let one = |id: &str, more: Value| json!([version(id, "1", "release", "2026-01-01", more)]);
    let hates = json!([needs("text"), { "project_id": "licht", "dependency_type": "incompatible" }]);
    versions(&s, "menu", one("menu", hates)).await;
    versions(&s, "extra", one("extra", json!([needs("menu")]))).await;
    versions(&s, "licht", one("licht", json!([]))).await;
    versions(&s, "text", json!([])).await;

    let maybe = |id: &str| Wanted { optional: true, ..want(id) };
    let p = plan(&api(&s).await, FIT, &["extra", "menu", "licht"].map(maybe), &BTreeSet::new()).await.unwrap();
    assert_eq!(p.files.iter().map(|f| f.project.as_str()).collect::<Vec<_>>(), ["licht"]);
    assert_eq!(p.impossible, ["text", "menu", "extra"]);
    assert_eq!(p.conflicts, []);
    // Chosen by the player: it comes, and the window says what is missing.
    let p = plan(&api(&s).await, FIT, &[want("menu")], &BTreeSet::new()).await.unwrap();
    assert_eq!((p.files.len(), p.impossible), (1, vec!["text".to_string()]));
}

#[tokio::test]
async fn exact_versions_and_conflicts() {
    let s = MockServer::start().await;
    let mut other = version("api", "a0", "release", "2025-01-01", json!([]));
    other["game_versions"] = json!(["1.20.1"]);
    Mock::given(path("/version/a0")).respond_with(ResponseTemplate::new(200).set_body_json(&other)).mount(&s).await;
    versions(&s, "api", json!([version("api", "a1", "release", "2026-01-01", json!([]))])).await;
    let exact = json!([{ "project_id": "api", "version_id": "a0", "dependency_type": "required" }, { "project_id": "feind", "dependency_type": "incompatible" }]);
    versions(&s, "menu", json!([version("menu", "m1", "release", "2026-01-01", exact)])).await;

    let there = BTreeSet::from(["feind".to_string()]);
    let p = plan(&api(&s).await, FIT, &[want("menu")], &there).await.unwrap();
    assert_eq!(p.files[1].version, "a1", "the named one is for another Minecraft version");
    assert_eq!(p.conflicts, [("menu".to_string(), "feind".to_string())]);
    // The player may choose any version.
    let p = plan(
        &api(&s).await,
        FIT,
        &[Wanted { project: "api".into(), version: Some("a0".into()), optional: false }],
        &there,
    )
    .await
    .unwrap();
    assert_eq!(p.files[0].version, "a0");
}

#[tokio::test]
async fn nothing_fits_or_the_file_is_not_from_there() {
    let s = MockServer::start().await;
    versions(&s, "leer", json!([])).await;
    assert_eq!(
        plan(&api(&s).await, FIT, &[want("leer")], &BTreeSet::new()).await.unwrap_err().code(),
        "CONTENT_NO_VERSION"
    );
    for (i, (key, value)) in
        [("url", "https://evil.example/a.jar"), ("filename", "../../a.jar"), ("filename", ".versteckt.jar")]
            .iter()
            .enumerate()
    {
        let mut v = version("x", "x1", "release", "2026-01-01", json!([]));
        v["files"][0][key] = json!(value);
        versions(&s, &format!("bad{i}"), json!([v])).await;
        let e = plan(&api(&s).await, FIT, &[want(&format!("bad{i}"))], &BTreeSet::new()).await.unwrap_err();
        assert_eq!(e.code(), "CONTENT_BAD_FILE", "{value}");
    }
}

#[tokio::test]
async fn search_asks_exactly_for_the_filters() {
    let s = MockServer::start().await;
    let hit = json!({ "project_id": "AANobbMI", "slug": "sodium", "title": "Sodium", "author": "a", "description": "§cSchnell\nund gut",
                      "display_categories": ["optimization"], "icon_url": "https://evil.example/x.png", "downloads": 5, "follows": 2, "date_modified": "2026-01-01" });
    Mock::given(method("GET"))
        .and(path("/search"))
        .and(query_param("query", "sod ium"))
        .and(query_param("index", "downloads"))
        .and(query_param("offset", "20"))
        .and(query_param("limit", "50"))
        .and(query_param(
            "facets",
            r#"[["project_type:mod"],["categories:quilt","categories:fabric"],["versions:1.21.10"],["categories:optimization"],["categories:utility"],["client_side:required","client_side:optional"]]"#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "hits": [hit], "total_hits": 21, "offset": 20, "limit": 50 })))
        .expect(1)
        .mount(&s)
        .await;
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let q = Query {
        kind: Project::Mod,
        text: " sod ium ".into(),
        loaders: list(loader_names("quilt", "1.21.10")),
        versions: list(&["1.21.10", "x\"],[\"y"]),
        categories: list(&["optimization", "utility"]),
        side: Some("client".into()),
        sort: Sort::Downloads,
        offset: 20,
        limit: 999,
    };
    let page = api(&s).await.search(&q).await.unwrap();
    assert_eq!(
        (page.total, page.hits[0].description.as_str(), page.hits[0].icon_url.as_deref()),
        (21, "Schnell und gut", None)
    );
}

#[tokio::test]
async fn files_are_recognised_and_errors_have_names() {
    let s = MockServer::start().await;
    let hash = "c".repeat(128);
    let found = json!({ hash.as_str(): version("menu", "m2", "release", "2026-01-01", json!([])) });
    Mock::given(method("POST"))
        .and(path("/version_files/update"))
        .and(body_partial_json(
            json!({ "algorithm": "sha512", "hashes": [hash], "loaders": ["fabric"], "game_versions": ["1.21.10"] }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(found))
        .mount(&s)
        .await;
    let updates = api(&s).await.updates(std::slice::from_ref(&hash), &["fabric"], "1.21.10", true).await.unwrap();
    assert_eq!(updates[&hash].id, "m2");

    for (status, code) in [(404, "MODRINTH_UNKNOWN"), (429, "MODRINTH_LIMITED"), (503, "MODRINTH_DOWN")] {
        Mock::given(path(format!("/version/v{status}"))).respond_with(ResponseTemplate::new(status)).mount(&s).await;
        assert_eq!(api(&s).await.version(&format!("v{status}")).await.unwrap_err().code(), code);
    }
    Mock::given(path("/version/quatsch"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>"))
        .mount(&s)
        .await;
    assert_eq!(api(&s).await.version("quatsch").await.unwrap_err().code(), "MODRINTH_DOWN");
    // Never sent at all.
    assert_eq!(api(&s).await.version("../../x").await.unwrap_err().code(), "MODRINTH_UNKNOWN");
    let gone = Modrinth::with(reqwest::Client::new(), "http://127.0.0.1:9/").unwrap();
    assert_eq!(gone.version("a").await.unwrap_err().code(), "network");
}

/// Really asks Modrinth. Not part of the normal tests.
#[tokio::test]
#[ignore = "needs the internet"]
async fn the_real_server() {
    let api = Modrinth::new().unwrap();
    let q = Query {
        kind: Project::Mod,
        text: "sodium".into(),
        loaders: vec!["fabric".into()],
        versions: vec!["1.21.10".into()],
        categories: vec![],
        side: None,
        sort: Sort::Relevance,
        offset: 0,
        limit: 5,
    };
    let page = api.search(&q).await.unwrap();
    assert!(page.hits.iter().any(|h| h.slug == "sodium"), "{page:?}");
    let p = plan(&api, FIT, &[want("modmenu")], &BTreeSet::new()).await.unwrap();
    let numbers: Vec<_> = p.files.iter().map(|f| format!("{} {}", f.project, f.file.filename)).collect();
    assert!(p.files.len() >= 2 && p.impossible.is_empty(), "{numbers:?}");
    println!("{numbers:?}");
    // The mods every new Fabric profile gets (`PACK` in content.ts): complete, and they get along.
    let pack = [
        "P7dR8mSH", "AANobbMI", "gvQqBUqZ", "uXXizFIs", "5ZwdcRci", "mOgUt4GM", "EsAfCjCV", "2M01OLQq", "9eGKb6K1",
        "zV5r3pPn", "kYuIpRLv", "9s6osm5g", "Ha28R6CL", "eXts2L7r",
    ];
    let maybe = pack.map(|id| Wanted { optional: true, ..want(id) });
    for minecraft in ["1.20.1", "1.21.10", "26.4.1"] {
        let p = plan(&api, Fit { minecraft, ..FIT }, &maybe, &BTreeSet::new()).await.unwrap();
        assert!(p.files.len() == pack.len() && p.impossible.is_empty() && p.conflicts.is_empty(), "{minecraft}: {p:?}");
    }
}
