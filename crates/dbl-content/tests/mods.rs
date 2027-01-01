//! Reading, switching and removing mods, with small jars made here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use dbl_content::mods::{add, list, missing, picture, put_back, remove, set_enabled, Kind};

fn jar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn folder(name: &str, files: &[(&str, Vec<u8>)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dbl-mods-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    dir
}

fn set(v: &[&str]) -> std::collections::BTreeSet<String> {
    v.iter().map(|s| s.to_string()).collect()
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nbild";

#[test]
fn every_loader_is_understood() {
    let library = jar(&[("fabric.mod.json", br#"{"id":"cloth-base","provides":["cloth"]}"#)]);
    // A line break inside of a text, as Fabric allows it.
    let fabric = jar(&[
        (
            "fabric.mod.json",
            b"{\"schemaVersion\":1,\"id\":\"lampe\",\"name\":\"\xc2\xa76Lampe\",\"version\":\"1.2\",\"description\":\"Macht\nLicht\",\
              \"authors\":[\"A\",{\"name\":\"B\"}],\"icon\":{\"16\":\"k.png\",\"128\":\"g.png\"},\
              \"depends\":{\"minecraft\":\"1.21.x\",\"fabric-api\":\"*\"},\"jars\":[{\"file\":\"META-INF/jars/lib.jar\"}]}",
        ),
        ("META-INF/jars/lib.jar", &library),
        ("g.png", PNG),
    ]);
    let quilt = jar(&[(
        "quilt.mod.json",
        br#"{"quilt_loader":{"id":"decke","version":"3","metadata":{"name":"Decke","contributors":{"C":"Owner"}},
            "depends":["quilt_loader","org.quiltmc.qsl:qsl",{"id":"fest"},{"id":"egal","optional":true}],"jars":[]}}"#,
    )]);
    let neo = jar(&[
        (
            "META-INF/neoforge.mods.toml",
            b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"maschine\"\ndisplayName=\"Maschine\"\nversion=\"${file.jarVersion}\"\ndescription='''Ein\nText'''\n\
              [[dependencies.maschine]]\nmodId=\"neoforge\"\ntype=\"required\"\n[[dependencies.maschine]]\nmodId=\"strom\"\ntype=\"required\"\n\
              [[dependencies.maschine]]\nmodId=\"zier\"\ntype=\"optional\"\n[[dependencies.maschine]]\nmodId=\"nurserver\"\ntype=\"required\"\nside=\"SERVER\"\n",
        ),
        ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\r\nImplementation-Version: 4.5.6\r\n"),
    ]);
    let old = jar(&[("mcmod.info", br#"[{"modid":"alt","name":"Alt","version":"0.1","authorList":["D"]}]"#)]);
    let dir = folder(
        "loaders",
        &[
            ("lampe.jar", fabric),
            ("decke.jar", quilt),
            ("maschine.jar", neo),
            ("alt.jar", old),
            ("kaputt.jar", b"kein Zip".to_vec()),
            ("notiz.txt", b"x".to_vec()),
        ],
    );
    let items = list(&dir, Kind::Mod, "fabric", None);
    let find = |f: &str| items.iter().find(|i| i.file == f).unwrap();
    assert_eq!(items.len(), 5, "a text file is no mod, a damaged jar is still shown");

    let lampe = &find("lampe.jar").meta;
    assert_eq!(
        (lampe.name.as_deref(), lampe.version.as_deref(), lampe.description.as_deref()),
        (Some("Lampe"), Some("1.2"), Some("Macht Licht"))
    );
    assert_eq!((&lampe.authors[..], lampe.icon.as_deref()), (&["A".to_string(), "B".into()][..], Some("g.png")));
    assert_eq!(lampe.provides, set(&["lampe", "cloth-base", "cloth"]), "also what is inside of it");
    assert_eq!(picture(&dir, Kind::Mod, "lampe.jar").unwrap(), PNG);
    assert!(!find("lampe.jar").wrong_loader);

    let decke = &find("decke.jar").meta;
    assert_eq!((decke.name.as_deref(), &decke.needs), (Some("Decke"), &set(&["quilt_loader", "qsl", "fest"])));
    assert!(find("decke.jar").wrong_loader, "Fabric does not read Quilt mods");

    let maschine = &find("maschine.jar").meta;
    assert_eq!((maschine.version.as_deref(), maschine.description.as_deref()), (Some("4.5.6"), Some("Ein Text")));
    assert_eq!(maschine.needs, set(&["neoforge", "strom"]));
    assert_eq!(find("alt.jar").meta.loaders, set(&["forge"]));
    assert!(!find("kaputt.jar").wrong_loader, "unknown is not wrong");

    let quilt = list(&dir, Kind::Mod, "quilt", None);
    assert!(!quilt.iter().any(|i| ["lampe.jar", "decke.jar"].contains(&i.file.as_str()) && i.wrong_loader));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_oldest_loader_a_mod_works_with() {
    let dir = folder("loader", &[]);
    let min = |range: &str| {
        let meta = format!(r#"{{"id":"a","depends":{{"fabricloader":{range}}}}}"#);
        std::fs::write(dir.join("a.jar"), jar(&[("fabric.mod.json", meta.as_bytes())])).unwrap();
        list(&dir, Kind::Mod, "fabric", None).remove(0).meta.min_loader
    };
    assert_eq!(min(r#"">=0.19.5""#).as_deref(), Some("0.19.5"));
    assert_eq!(min(r#"[">= 0.14.0-beta.2"]"#).as_deref(), Some("0.14.0-beta.2"));
    for other in [r#""*""#, r#"">=0.14 <0.16""#, r#"[">=0.14", ">=0.15"]"#, r#"">=x""#, "5", r#"">=""#] {
        assert_eq!(min(other), None, "{other}");
    }
    assert_eq!(min(r#"">=0.19.5"}, "environment":"server", "x":{"y":1"#), None, "only for servers");
}

#[test]
fn what_is_missing() {
    let meta =
        |id: &str, needs: &str| jar(&[("fabric.mod.json", format!(r#"{{"id":"{id}","depends":{needs}}}"#).as_bytes())]);
    let dir = folder(
        "missing",
        &[
            ("a.jar", meta("a", r#"{"minecraft":"*","fabricloader":">=0.15","lib":"*","weg":"*"}"#)),
            ("b.jar", meta("b", r#"{"weg":"*","a":"*"}"#)),
            ("lib.jar.disabled", meta("lib", "{}")),
            ("aus.jar.disabled", meta("aus", r#"{"fehlt":"*"}"#)),
        ],
    );
    let found = missing(&list(&dir, Kind::Mod, "fabric", None));
    let short: Vec<_> = found.iter().map(|m| (m.id.as_str(), m.needed_by.join(","), m.disabled.as_deref())).collect();
    assert_eq!(short, [("lib", "a".to_string(), Some("lib.jar.disabled")), ("weg", "a,b".to_string(), None)]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn on_off_remove_and_back() {
    let one = jar(&[("fabric.mod.json", br#"{"id":"eins"}"#)]);
    let dir = folder("switch", &[("eins.jar", one.clone())]);
    let trash = dir.join("papierkorb");
    let names = |dir: &Path| {
        list(dir, Kind::Mod, "fabric", None).iter().map(|i| (i.file.clone(), i.enabled)).collect::<Vec<_>>()
    };

    let off = set_enabled(&dir, Kind::Mod, "eins.jar", false).unwrap();
    assert_eq!(names(&dir), [("eins.jar.disabled".to_string(), false)]);
    assert_eq!(set_enabled(&dir, Kind::Mod, &off, false).unwrap(), off, "twice changes nothing");
    // The same mod was added again meanwhile: neither of the two gets lost.
    std::fs::write(dir.join("eins.jar"), &one).unwrap();
    assert_eq!(set_enabled(&dir, Kind::Mod, &off, true).unwrap_err().code(), "CONTENT_EXISTS");
    std::fs::remove_file(dir.join("eins.jar")).unwrap();
    assert_eq!(set_enabled(&dir, Kind::Mod, &off, true).unwrap(), "eins.jar");

    let key = remove(&dir, Kind::Mod, "eins.jar", &trash, 7).unwrap();
    assert!(names(&dir).is_empty());
    assert_eq!(put_back(&dir, &trash, &key).unwrap(), "eins.jar");
    assert_eq!(names(&dir), [("eins.jar".to_string(), true)]);
    // As long as a name may be: with the time in front it is longer than that in the trash.
    let long = format!("{}.jar", "x".repeat(196));
    std::fs::rename(dir.join("eins.jar"), dir.join(&long)).unwrap();
    let key = remove(&dir, Kind::Mod, &long, &trash, 1_800_000_000).unwrap();
    assert_eq!(put_back(&dir, &trash, &key).unwrap(), long);
    std::fs::rename(dir.join(&long), dir.join("eins.jar")).unwrap();
    for bad in ["../eins.jar", "7~../eins.jar", "eins.jar", "", "~eins.jar", "../7~eins.jar"] {
        assert!(put_back(&dir, &trash, bad).is_err(), "{bad}");
    }
    std::fs::write(dir.join("options.txt"), "x").unwrap();
    for bad in ["options.txt", "../switch", "..", "fehlt.jar", "papierkorb"] {
        assert!(remove(&dir, Kind::Mod, bad, &trash, 7).is_err(), "{bad}");
        assert!(set_enabled(&dir, Kind::Mod, bad, false).is_err(), "{bad}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn own_files_are_added_but_never_over_others() {
    let dir = folder("add", &[]);
    let from = folder(
        "add-from",
        &[("neu.jar", jar(&[("x", b"1")])), ("bild.jar", PNG.to_vec()), ("paket.zip", jar(&[("pack.mcmeta", b"{}")]))],
    );
    let mods = dir.join("mods");
    assert_eq!(add(&mods, Kind::Mod, &from.join("neu.jar")).unwrap(), "neu.jar");
    assert_eq!(add(&mods, Kind::Mod, &from.join("neu.jar")).unwrap_err().code(), "CONTENT_EXISTS");
    set_enabled(&mods, Kind::Mod, "neu.jar", false).unwrap();
    assert_eq!(add(&mods, Kind::Mod, &from.join("neu.jar")).unwrap_err().code(), "CONTENT_EXISTS");
    for bad in ["bild.jar", "paket.zip", "fehlt.jar"] {
        assert_eq!(add(&mods, Kind::Mod, &from.join(bad)).unwrap_err().code(), "CONTENT_BAD_FILE", "{bad}");
    }
    assert_eq!(add(&dir.join("resourcepacks"), Kind::ResourcePack, &from.join("paket.zip")).unwrap(), "paket.zip");
    assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 1, "nothing half is left");
    for d in [dir, from] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn resource_packs_and_the_cache() {
    let pack = |text: &str| {
        jar(&[
            ("pack.mcmeta", format!(r#"{{"pack":{{"pack_format":1,"description":{text}}}}}"#).as_bytes()),
            ("pack.png", PNG),
        ])
    };
    let dir = folder(
        "packs",
        &[("a.zip", pack(r#""§lSchöner""#)), ("b.zip", pack(r#"[{"text":"Zwei "},{"text":"Teile","extra":["!"]}]"#))],
    );
    std::fs::create_dir_all(dir.join("offen")).unwrap();
    std::fs::write(dir.join("offen/pack.mcmeta"), r#"{"pack":{"description":{"text":"Ordner"}}}"#).unwrap();
    std::fs::create_dir_all(dir.join("kein-paket")).unwrap();
    let cache = dir.join("cache/liste.json");
    let read = || {
        list(&dir, Kind::ResourcePack, "vanilla", Some(&cache))
            .into_iter()
            .map(|i| (i.file, i.meta.description.unwrap_or_default(), i.is_folder))
            .collect::<Vec<_>>()
    };
    let expected = [("a.zip", "Schöner", false), ("b.zip", "Zwei Teile!", false), ("offen", "Ordner", true)];
    assert_eq!(read(), expected.map(|(f, d, o)| (f.to_string(), d.to_string(), o)));
    // From the cache now; a new file under the same name is read again.
    let text = std::fs::read_to_string(&cache).unwrap();
    std::fs::write(&cache, text.replace("Schöner", "Aus dem Cache")).unwrap();
    assert_eq!(read()[0].1, "Aus dem Cache");
    std::fs::write(dir.join("a.zip"), pack(r#""Ganz neu und länger""#)).unwrap();
    assert_eq!(read()[0].1, "Ganz neu und länger");
    std::fs::write(&cache, "kaputt").unwrap();
    assert_eq!(read()[0].1, "Ganz neu und länger");
    assert_eq!(picture(&dir, Kind::ResourcePack, "a.zip").unwrap(), PNG);
    std::fs::remove_dir_all(&dir).unwrap();
}
