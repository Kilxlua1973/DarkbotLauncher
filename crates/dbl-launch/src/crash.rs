//! Why did the game end? Looks through the last log lines (and a crash report) for known
//! causes. Each finding has a stable code; the UI shows cause and fix in DE/EN.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// e.g. `OUT_OF_MEMORY`, `WRONG_JAVA`, `MISSING_MOD`
    pub code: &'static str,
    /// Details for the text, e.g. the needed Java version or "Sodium → fabric-api".
    pub detail: Option<String>,
    /// Which mod needs which version of what (`LOADER_TOO_OLD`, `WRONG_MOD_VERSION`).
    pub mismatch: Option<Mismatch>,
}

impl Finding {
    fn new(code: &'static str, detail: Option<String>) -> Self {
        Self { code, detail, mismatch: None }
    }
}

/// A mod needs another version of something that is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mismatch {
    /// The mod that needs it.
    pub by: String,
    /// What it needs: a mod, the loader, Minecraft.
    pub what: String,
    /// The version, or what Fabric says about it ("any 0.5.x version").
    pub wants: String,
    /// `wants` is a version, and every later one is right too.
    pub or_later: bool,
    /// The version that is there.
    pub has: String,
}

/// All codes (the UI must have a text for each; checked by a test there).
pub const ALL_CODES: &[&str] = &[
    "OUT_OF_MEMORY",
    "HEAP_TOO_LARGE",
    "WRONG_JAVA",
    "BAD_JVM_ARGUMENT",
    "MISSING_MOD",
    "LOADER_TOO_OLD",
    "WRONG_MOD_VERSION",
    "GRAPHICS_DRIVER",
    "XRANDR_MISSING",
    "NATIVES",
    "JVM_CRASH",
    "UNKNOWN_CRASH",
];

/// `class file version 65.0` → Java 21
fn java_for_class_version(line: &str) -> Option<u32> {
    let i = line.find("class file version ")?;
    let num: String = line[i + 19..].chars().take_while(char::is_ascii_digit).collect();
    num.parse::<u32>().ok().filter(|v| *v >= 45).map(|v| v - 44)
}

/// Fabric: `Mod 'Sodium' (sodium) 0.5.8 requires any version of fabric-api, which is missing!`
fn missing_mod(line: &str) -> Option<String> {
    if !(line.contains("requires") && line.contains("which is missing")) {
        return None;
    }
    let name = line.split('\'').nth(1).unwrap_or("?");
    let dep = line
        .split(" of ")
        .nth(1)
        .and_then(|r| r.split(", which is missing").next())
        .and_then(|r| r.split_whitespace().next())
        .unwrap_or("?");
    Some(format!("{name} → {dep}"))
}

/// Fabric: `Mod 'Zoomify' (zoomify) 2.15 requires version 0.19.5 or later of mod 'Fabric Loader'
/// (fabricloader), but only the wrong version is present: 0.19.2!` Returns the id of what is needed, too.
fn mismatch(line: &str) -> Option<(String, Mismatch)> {
    let (needs, has) = line.split_once(", but only the wrong version")?;
    let has = has.split_once("present: ")?.1.trim().trim_end_matches('!');
    let (by, needs) = needs.split_once("Mod '")?.1.split_once(" requires ")?;
    let (wants, what) = needs.split_once(" of ")?;
    // A name can have a `'` in it; the id behind it cannot.
    let what = what.strip_prefix("mod ").unwrap_or(what);
    let (what, id) = match what.strip_prefix('\'').and_then(|w| w.split_once("' (")) {
        Some((name, id)) => (name, id.trim_end_matches(')')),
        None => (what, what),
    };
    let later = wants.strip_prefix("version ").and_then(|w| w.strip_suffix(" or later"));
    let short = |s: &str| s.chars().take(120).collect::<String>();
    let found = Mismatch {
        by: short(by.split_once("' (").map_or(by, |(name, _)| name)),
        what: short(what),
        wants: short(later.or_else(|| wants.strip_prefix("version ")).unwrap_or(wants)),
        or_later: later.is_some(),
        has: short(has),
    };
    Some((id.to_string(), found))
}

/// More than this many do not help anybody.
const MAX_MISMATCHES: usize = 5;

/// `exit_code`: `None` if the game was killed; `stopped_by_user` skips the analysis.
pub fn analyze(lines: &[String], exit_code: Option<i32>, stopped_by_user: bool) -> Vec<Finding> {
    if stopped_by_user || exit_code == Some(0) {
        return Vec::new();
    }
    let mut out: Vec<Finding> = Vec::new();
    let mut add = |code: &'static str, detail: Option<String>| {
        if !out.iter().any(|f| f.code == code) {
            out.push(Finding::new(code, detail));
        }
    };
    // Minecraft 26 tries Vulkan and OpenGL. One of the two may fail, that is normal.
    let no_backend =
        ["Vulkan", "OpenGL"].iter().all(|b| lines.iter().any(|l| l.contains(&format!("Failed to create backend {b}"))));
    if no_backend {
        add("GRAPHICS_DRIVER", None);
    }
    for line in lines {
        let l = line.as_str();
        if l.contains("java.lang.OutOfMemoryError") {
            add("OUT_OF_MEMORY", None);
        }
        if l.contains("Could not reserve enough space for")
            || l.contains("Invalid maximum heap size")
            || l.contains("Initial heap size set to a larger value")
        {
            add("HEAP_TOO_LARGE", None);
        }
        if l.contains("UnsupportedClassVersionError") || l.contains("compiled by a more recent version of the Java") {
            add("WRONG_JAVA", java_for_class_version(l).map(|j| j.to_string()));
        }
        if l.contains("Unrecognized VM option") || l.contains("Unrecognized option:") {
            let opt = l.split(['\'', ':']).nth(1).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            add("BAD_JVM_ARGUMENT", opt);
        }
        if let Some(d) = missing_mod(l) {
            add("MISSING_MOD", Some(d));
        }
        if l.contains("GLFW error 65542")
            || l.contains("GLFW error 65543")
            || l.contains("The driver does not appear to support OpenGL")
            || l.contains("Pixel format not accelerated")
            // "~~ERROR~~": a detail of every old crash report without a window, not the cause.
            || (l.contains("No OpenGL context found") && !l.contains("~~ERROR~~"))
            // Windows' own OpenGL 1.1, when there is no driver at all.
            || (l.contains("not available in the current context was called") && l.contains("Render thread"))
        {
            add("GRAPHICS_DRIVER", None);
        }
        if l.contains("LinuxDisplay.getAvailableDisplayModes") {
            add("XRANDR_MISSING", None);
        }
        if l.contains("java.lang.UnsatisfiedLinkError") || l.contains("Failed to locate library") {
            add("NATIVES", None);
        }
        if l.contains("A fatal error has been detected by the Java Runtime Environment") {
            add("JVM_CRASH", None);
        }
    }
    let mut wrong: Vec<Finding> = Vec::new();
    for (id, mut m) in lines.iter().filter_map(|l| mismatch(l)) {
        if id == "java" {
            m.what = "Java".into();
        }
        let code = match id.as_str() {
            "fabricloader" if m.or_later => "LOADER_TOO_OLD",
            // "Automatic" takes the Java of this Minecraft. A mod that wants a newer one does not get it so.
            "java" if m.or_later && m.by == "Minecraft" => "WRONG_JAVA",
            _ => "WRONG_MOD_VERSION",
        };
        // One loader and one Java for all: the first is enough. Mods can be wrong one by one.
        let once = code != "WRONG_MOD_VERSION" && out.iter().chain(&wrong).any(|f| f.code == code);
        if once || wrong.len() == MAX_MISMATCHES || wrong.iter().any(|f| f.mismatch.as_ref() == Some(&m)) {
            continue;
        }
        wrong.push(match code {
            "WRONG_JAVA" => Finding::new(code, Some(m.wants)),
            _ => Finding { code, detail: None, mismatch: Some(m) },
        });
    }
    out.append(&mut wrong);
    if out.is_empty() {
        out.push(Finding::new("UNKNOWN_CRASH", exit_code.map(|c| c.to_string())));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<String> {
        s.lines().map(str::to_string).collect()
    }

    #[test]
    fn known_causes() {
        let f =
            analyze(&lines("Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space"), Some(1), false);
        assert_eq!(f[0].code, "OUT_OF_MEMORY");
        let f = analyze(&lines("Error: LinkageError occurred while loading main class net.minecraft.client.main.Main\n\tjava.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 52.0"), Some(1), false);
        assert_eq!(f, vec![Finding::new("WRONG_JAVA", Some("21".into()))]);
        let f = analyze(
            &lines(
                "Error occurred during initialization of VM\nCould not reserve enough space for 8388608KB object heap",
            ),
            Some(1),
            false,
        );
        assert_eq!(f[0].code, "HEAP_TOO_LARGE");
        let f = analyze(
            &lines("Unrecognized VM option 'UseConcMarkSweepGC'\nError: Could not create the Java Virtual Machine."),
            Some(1),
            false,
        );
        assert_eq!(f, vec![Finding::new("BAD_JVM_ARGUMENT", Some("UseConcMarkSweepGC".into()))]);
        let f = analyze(&lines("net.fabricmc.loader.impl.FormattedException: Mod resolution encountered an incompatible mod set!\n\t - Mod 'Sodium' (sodium) 0.5.8 requires any version of fabric-api, which is missing!"), Some(1), false);
        assert_eq!(f, vec![Finding::new("MISSING_MOD", Some("Sodium → fabric-api".into()))]);
        let f = analyze(&lines("[LWJGL] GLFW_API_UNAVAILABLE error\nGLFW error 65542: WGL: The driver does not appear to support OpenGL."), Some(-1), false);
        assert_eq!(f[0].code, "GRAPHICS_DRIVER");
        let f = analyze(&lines("java.lang.UnsatisfiedLinkError: no lwjgl64 in java.library.path"), Some(1), false);
        assert_eq!(f[0].code, "NATIVES");
        let f = analyze(&lines("# A fatal error has been detected by the Java Runtime Environment:"), Some(134), false);
        assert_eq!(f[0].code, "JVM_CRASH");
    }

    /// Lines from a real start: a mod needs a newer Fabric Loader than the profile has.
    #[test]
    fn wrong_versions() {
        let real = "net.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!\n\
            A potential solution has been determined, this may resolve your problem:\n\
            \t - Replace mod 'Fabric Loader' (fabricloader) 0.19.2 with version 0.19.5 or later.\n\
            More details:\n\
            \t - Mod 'Fabric Language Kotlin' (fabric-language-kotlin) 1.14.4+kotlin.2.5.0 requires version 0.19.5 or later of mod 'Fabric Loader' (fabricloader), but only the wrong version is present: 0.19.2!";
        let loader = Mismatch {
            by: "Fabric Language Kotlin".into(),
            what: "Fabric Loader".into(),
            wants: "0.19.5".into(),
            or_later: true,
            has: "0.19.2".into(),
        };
        let found = |code, m: &Mismatch| Finding { code, detail: None, mismatch: Some(m.clone()) };
        // The log has it twice: once from the loader, once from the error.
        let f = analyze(&lines(&format!("{real}\n{real}")), Some(1), false);
        assert_eq!(f, vec![found("LOADER_TOO_OLD", &loader)]);

        let other = "\t - Mod 'Bob's Mod' (bob) 1.0 requires any 0.5.x version of sodium, but only the wrong version is present: 0.6.13+mc1.21.10!";
        let sodium = Mismatch {
            by: "Bob's Mod".into(),
            what: "sodium".into(),
            wants: "any 0.5.x version".into(),
            or_later: false,
            has: "0.6.13+mc1.21.10".into(),
        };
        let f = analyze(&lines(&format!("{other}\n{real}")), Some(1), false);
        assert_eq!(f, vec![found("WRONG_MOD_VERSION", &sodium), found("LOADER_TOO_OLD", &loader)]);

        let java = "\t - Mod 'Minecraft' (minecraft) 1.21.10 requires version 21 or later of 'OpenJDK 64-Bit Server VM' (java), but only the wrong version is present: 17!";
        assert_eq!(analyze(&lines(java), Some(1), false), vec![Finding::new("WRONG_JAVA", Some("21".into()))]);

        let f = analyze(&lines(&java.replace("'Minecraft' (minecraft)", "'Lampe' (lampe)")), Some(1), false);
        assert_eq!((f[0].code, f[0].mismatch.as_ref().unwrap().what.as_str()), ("WRONG_MOD_VERSION", "Java"));

        let many: String =
            (0..9).map(|n| other.replace("bob", "x").replace("Bob's Mod", &format!("M{n}")) + "\n").collect();
        assert_eq!(analyze(&lines(&many), Some(1), false).len(), MAX_MISMATCHES);
    }

    /// Lines from real starts without a graphics driver (Windows, Linux) and without `xrandr`.
    #[test]
    fn graphics_problems() {
        let codes = |s: &str| analyze(&lines(s), Some(1), false).iter().map(|f| f.code).collect::<Vec<_>>();
        let vulkan = "<log4j:Message><![CDATA[Failed to create backend Vulkan]]></log4j:Message>";
        let opengl = "<log4j:Message><![CDATA[Failed to create backend OpenGL]]></log4j:Message>";
        assert_eq!(codes(&format!("{vulkan}\n{opengl}")), ["GRAPHICS_DRIVER"]);
        assert_eq!(codes(vulkan), ["UNKNOWN_CRASH"], "without Vulkan the game takes OpenGL");
        let fatal = "FATAL ERROR in native method: [LWJGL] Thread[#3,Render thread,5,main]: No context is current or \
                     a function that is not available in the current context was called. The JVM will abort execution.";
        assert_eq!(codes(&format!("{vulkan}\n{fatal}")), ["GRAPHICS_DRIVER"]);

        let xrandr = "Caused by: java.lang.ArrayIndexOutOfBoundsException: 0\n\
                      \tat org.lwjgl.opengl.LinuxDisplay.getAvailableDisplayModes(LinuxDisplay.java:951)";
        let detail = "\tOpenGL: ~~ERROR~~ RuntimeException: No OpenGL context found in the current thread.";
        assert_eq!(codes(&format!("{xrandr}\n{detail}")), ["XRANDR_MISSING"]);
        assert_eq!(codes(detail), ["UNKNOWN_CRASH"]);
        assert_eq!(
            codes("java.lang.RuntimeException: No OpenGL context found in the current thread."),
            ["GRAPHICS_DRIVER"]
        );
    }

    #[test]
    fn normal_end_and_unknown() {
        assert!(analyze(&lines("java.lang.OutOfMemoryError"), Some(0), false).is_empty());
        assert!(analyze(&lines("java.lang.OutOfMemoryError"), None, true).is_empty(), "stopped by the user");
        assert_eq!(
            analyze(&lines("something odd"), Some(255), false),
            vec![Finding::new("UNKNOWN_CRASH", Some("255".into()))]
        );
        assert!(ALL_CODES.contains(&"UNKNOWN_CRASH"));
    }
}
