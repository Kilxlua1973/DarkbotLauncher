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
}

/// All codes (the UI must have a text for each; checked by a test there).
pub const ALL_CODES: &[&str] = &[
    "OUT_OF_MEMORY",
    "HEAP_TOO_LARGE",
    "WRONG_JAVA",
    "BAD_JVM_ARGUMENT",
    "MISSING_MOD",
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

/// `exit_code`: `None` if the game was killed; `stopped_by_user` skips the analysis.
pub fn analyze(lines: &[String], exit_code: Option<i32>, stopped_by_user: bool) -> Vec<Finding> {
    if stopped_by_user || exit_code == Some(0) {
        return Vec::new();
    }
    let mut out: Vec<Finding> = Vec::new();
    let mut add = |code: &'static str, detail: Option<String>| {
        if !out.iter().any(|f| f.code == code) {
            out.push(Finding { code, detail });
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
    if out.is_empty() {
        out.push(Finding { code: "UNKNOWN_CRASH", detail: exit_code.map(|c| c.to_string()) });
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
        assert_eq!(f, vec![Finding { code: "WRONG_JAVA", detail: Some("21".into()) }]);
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
        assert_eq!(f, vec![Finding { code: "BAD_JVM_ARGUMENT", detail: Some("UseConcMarkSweepGC".into()) }]);
        let f = analyze(&lines("net.fabricmc.loader.impl.FormattedException: Mod resolution encountered an incompatible mod set!\n\t - Mod 'Sodium' (sodium) 0.5.8 requires any version of fabric-api, which is missing!"), Some(1), false);
        assert_eq!(f, vec![Finding { code: "MISSING_MOD", detail: Some("Sodium → fabric-api".into()) }]);
        let f = analyze(&lines("[LWJGL] GLFW_API_UNAVAILABLE error\nGLFW error 65542: WGL: The driver does not appear to support OpenGL."), Some(-1), false);
        assert_eq!(f[0].code, "GRAPHICS_DRIVER");
        let f = analyze(&lines("java.lang.UnsatisfiedLinkError: no lwjgl64 in java.library.path"), Some(1), false);
        assert_eq!(f[0].code, "NATIVES");
        let f = analyze(&lines("# A fatal error has been detected by the Java Runtime Environment:"), Some(134), false);
        assert_eq!(f[0].code, "JVM_CRASH");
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
            vec![Finding { code: "UNKNOWN_CRASH", detail: Some("255".into()) }]
        );
        assert!(ALL_CODES.contains(&"UNKNOWN_CRASH"));
    }
}
