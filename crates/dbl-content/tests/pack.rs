//! Modpacks: good ones, and everything that must never get through.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Cursor, Write};
use std::path::PathBuf;

use dbl_content::pack::{is_allowed, is_pack, read, unpack};
use dbl_core::instance::Loader;
use serde_json::{json, Value};

fn save(name: &str, index: &Value, more: &[(&str, &str)]) -> PathBuf {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("modrinth.index.json", opts).unwrap();
    zip.write_all(index.to_string().as_bytes()).unwrap();
    for (name, text) in more {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    let path = std::env::temp_dir().join(format!("dbl-pack-{name}-{}.mrpack", std::process::id()));
    std::fs::write(&path, zip.finish().unwrap().into_inner()).unwrap();
    path
}

fn file(path: &str) -> Value {
    json!({ "path": path, "hashes": { "sha1": "a".repeat(40), "sha512": "b".repeat(128) }, "fileSize": 10,
            "downloads": ["https://cdn.modrinth.com/data/x/versions/y/a.jar"] })
}

fn index(files: Vec<Value>) -> Value {
    json!({ "formatVersion": 1, "game": "minecraft", "versionId": "2.0", "name": "§6Mein Paket", "files": files,
            "dependencies": { "minecraft": "1.21.10", "fabric-loader": "0.20.1" } })
}

#[test]
fn a_good_pack() {
    let mut server_only = file("mods/server.jar");
    server_only["env"] = json!({ "client": "unsupported", "server": "required" });
    let files = vec![file("mods/a.jar"), file("resourcepacks/Schöne Welt.zip"), server_only];
    let more = [
        ("overrides/config/a.toml", "allgemein"),
        ("overrides/options.txt", "allgemein"),
        ("client-overrides/options.txt", "für Spieler"),
        ("server-overrides/server.properties", "x"),
        ("liesmich.txt", "x"),
    ];
    let path = save("good", &index(files), &more);
    assert!(is_pack(&path));
    let pack = read(&path).unwrap();
    assert_eq!((pack.name.as_str(), pack.version.as_str(), pack.minecraft.as_str()), ("Mein Paket", "2.0", "1.21.10"));
    assert_eq!(pack.loader, Loader::Fabric { version: "0.20.1".into() });
    assert_eq!(pack.files.len(), 2, "what only a server needs is left out");

    let game = std::env::temp_dir().join(format!("dbl-pack-game-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&game);
    let tasks = pack.tasks(&game);
    assert_eq!(tasks[0].dest, game.join("mods").join("a.jar"));
    assert_eq!((tasks[0].sha512.as_deref(), tasks[0].size), (Some("b".repeat(128).as_str()), Some(10)));
    assert_eq!(unpack(&path, &game).unwrap(), 3);
    assert_eq!(std::fs::read_to_string(game.join("options.txt")).unwrap(), "für Spieler");
    assert!(
        game.join("config/a.toml").is_file()
            && !game.join("server.properties").exists()
            && !game.join("liesmich.txt").exists()
    );
    std::fs::remove_dir_all(&game).unwrap();
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn nothing_gets_out_of_the_profile() {
    for (i, bad) in [
        "../../.ssh/authorized_keys",
        "/etc/passwd",
        "C:/Windows/x.dll",
        "mods\\..\\..\\x.jar",
        "mods/../../x",
        "",
        "mods/nul.jar",
    ]
    .iter()
    .enumerate()
    {
        let path = save(&format!("out-{i}"), &index(vec![file(bad)]), &[]);
        assert_eq!(read(&path).unwrap_err().code(), "PACK_INVALID", "{bad}");
        std::fs::remove_file(&path).unwrap();
    }
    for (i, bad) in ["overrides/../../raus.txt", "overrides//etc/x", "client-overrides/..\\raus.txt"].iter().enumerate()
    {
        let path = save(&format!("over-{i}"), &index(vec![]), &[(bad, "x")]);
        let game = std::env::temp_dir().join(format!("dbl-pack-out-{i}-{}", std::process::id())).join("tief/drin");
        std::fs::create_dir_all(&game).unwrap();
        assert_eq!(unpack(&path, &game).unwrap_err().code(), "PACK_INVALID", "{bad}");
        assert_eq!(std::fs::read_dir(&game).unwrap().count(), 0);
        std::fs::remove_dir_all(game.ancestors().nth(2).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
    }
}

#[test]
fn only_known_servers_and_only_with_a_checksum() {
    for good in [
        "https://cdn.modrinth.com/data/a/b.jar",
        "https://github.com/a/b/releases/download/1/b.jar",
        "https://gitlab.com/a/b.jar",
    ] {
        assert!(is_allowed(good), "{good}");
    }
    let bad_urls = [
        "http://cdn.modrinth.com/a.jar",
        "https://cdn.modrinth.com.evil.example/a.jar",
        "https://evil.example/cdn.modrinth.com/a.jar",
        "https://cdn.modrinth.com@evil.example/a.jar",
        "https://user:pw@github.com/a.jar",
        "https://github.com:8443/a.jar",
        "file:///etc/passwd",
        "",
    ];
    for (i, bad) in bad_urls.iter().enumerate() {
        assert!(!is_allowed(bad), "{bad}");
        let mut f = file("mods/a.jar");
        f["downloads"] = json!(["https://cdn.modrinth.com/data/x/a.jar", bad]);
        let path = save(&format!("url-{i}"), &index(vec![f]), &[]);
        assert!(read(&path).is_err(), "{bad}");
        std::fs::remove_file(&path).unwrap();
    }
    let change = |name: &str, f: &dyn Fn(&mut Value)| {
        let mut i = index(vec![file("mods/a.jar")]);
        f(&mut i);
        let path = save(name, &i, &[]);
        let code = read(&path).err().map(|e| e.code());
        std::fs::remove_file(&path).unwrap();
        code
    };
    assert_eq!(change("ok", &|_| {}), None);
    let invalid = Some("PACK_INVALID");
    assert_eq!(change("hash", &|i| i["files"][0]["hashes"]["sha512"] = json!("abc")), invalid);
    assert_eq!(change("no-hash", &|i| i["files"][0]["hashes"] = json!({ "sha1": "a".repeat(40) })), invalid);
    assert_eq!(change("no-url", &|i| i["files"][0]["downloads"] = json!([])), invalid);
    assert_eq!(change("format", &|i| i["formatVersion"] = json!(2)), invalid);
    assert_eq!(change("game", &|i| i["game"] = json!("anderes")), invalid);
    assert_eq!(change("version", &|i| i["dependencies"] = json!({ "fabric-loader": "1" })), invalid);
    assert_eq!(change("two", &|i| i["dependencies"]["forge"] = json!("1")), invalid);
    assert_eq!(change("size", &|i| i["files"][0]["fileSize"] = json!(9u64 * 1024 * 1024 * 1024)), invalid);
    let other = |path: &str| {
        let mut f = file(path);
        f["hashes"]["sha512"] = json!("c".repeat(128));
        f
    };
    assert_eq!(change("twice", &|i| i["files"] = json!([file("mods/a.jar"), other("mods/A.jar")])), invalid);
    assert_eq!(
        change("twice-bad", &|i| {
            let mut f = file("mods/a.jar");
            f["downloads"] = json!(["https://evil.example/a.jar"]);
            i["files"] = json!([file("mods/a.jar"), f]);
        }),
        invalid,
        "a second entry is checked like every other one"
    );
}

#[test]
fn the_same_file_listed_twice_is_loaded_once() {
    let mut big = file("mods/A.jar");
    big["hashes"]["sha512"] = json!("B".repeat(128));
    let path = save("same", &index(vec![file("mods/a.jar"), file("mods/b.jar"), file("mods/a.jar"), big]), &[]);
    let pack = read(&path).unwrap();
    assert_eq!(
        pack.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
        [PathBuf::from("mods").join("a.jar"), PathBuf::from("mods").join("b.jar")]
    );
    std::fs::remove_file(&path).unwrap();
}

/// A pack from this computer: DBL_TEST_PACK=/path/to/x.mrpack cargo test -p dbl-content --test pack -- --ignored
#[test]
#[ignore = "needs a pack"]
fn a_pack_from_here() {
    let path = PathBuf::from(std::env::var("DBL_TEST_PACK").unwrap());
    let pack = read(&path).unwrap();
    println!("{} {} {:?}: {} files, {} bytes", pack.name, pack.minecraft, pack.loader, pack.files.len(), pack.bytes);
    let game = std::env::temp_dir().join(format!("dbl-pack-here-{}", std::process::id()));
    std::fs::create_dir_all(&game).unwrap();
    println!("unpacked: {}", unpack(&path, &game).unwrap());
    std::fs::remove_dir_all(&game).unwrap();
}

#[test]
fn other_files_are_no_packs() {
    let path = std::env::temp_dir().join(format!("dbl-pack-none-{}", std::process::id()));
    std::fs::write(&path, "kein Zip").unwrap();
    assert!(!is_pack(&path) && read(&path).is_err());
    std::fs::remove_file(&path).unwrap();
    assert!(!is_pack(&path));
}
