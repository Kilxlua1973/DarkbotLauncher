//! Platform names of Mojang and Adoptium for this computer.

use dbl_download::Os;

/// Mojang's platform key in the Java runtime index, or `None` if Mojang offers nothing.
pub fn mojang_platform(os: &Os) -> Option<&'static str> {
    match (os.name, os.arch) {
        ("windows", "x86_64") => Some("windows-x64"),
        ("windows", "x86") => Some("windows-x86"),
        ("windows", "arm64") => Some("windows-arm64"),
        ("osx", "x86_64") => Some("mac-os"),
        ("osx", "arm64") => Some("mac-os-arm64"),
        ("linux", "x86_64") => Some("linux"),
        ("linux", "x86") => Some("linux-i386"),
        _ => None,
    }
}

/// `(os, arch)` as the Adoptium API names them.
pub fn adoptium_platform(os: &Os) -> Option<(&'static str, &'static str)> {
    let o = match os.name {
        "windows" => "windows",
        "osx" => "mac",
        "linux" => "linux",
        _ => return None,
    };
    let a = match os.arch {
        "x86_64" => "x64",
        "x86" => "x32",
        "arm64" => "aarch64",
        "arm32" => "arm",
        _ => return None,
    };
    Some((o, a))
}

/// Name of the Java binary on this system. On Windows `javaw.exe` starts without a console.
pub fn java_binary_names(os: &Os) -> (&'static str, Option<&'static str>) {
    if os.name == "windows" {
        ("java.exe", Some("javaw.exe"))
    } else {
        ("java", None)
    }
}

/// Mojang's component for a Java major version, used when a version file names only the
/// major version (or none at all, for very old versions: Java 8).
pub fn component_for_major(major: u32) -> &'static str {
    match major {
        0..=8 => "jre-legacy",
        9..=16 => "java-runtime-alpha",
        17..=20 => "java-runtime-gamma",
        21..=24 => "java-runtime-delta",
        _ => "java-runtime-epsilon",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_names() {
        let os = |name, arch| Os { name, arch };
        assert_eq!(mojang_platform(&os("linux", "x86_64")), Some("linux"));
        assert_eq!(mojang_platform(&os("osx", "arm64")), Some("mac-os-arm64"));
        assert_eq!(mojang_platform(&os("windows", "x86_64")), Some("windows-x64"));
        assert_eq!(mojang_platform(&os("linux", "arm64")), None, "Mojang hat nichts für Linux auf ARM");
        assert_eq!(adoptium_platform(&os("linux", "arm64")), Some(("linux", "aarch64")));
        assert_eq!(adoptium_platform(&os("osx", "x86_64")), Some(("mac", "x64")));
        assert_eq!(java_binary_names(&os("windows", "x86_64")), ("java.exe", Some("javaw.exe")));
        assert_eq!(component_for_major(8), "jre-legacy");
        assert_eq!(component_for_major(21), "java-runtime-delta");
        assert_eq!(component_for_major(25), "java-runtime-epsilon");
    }
}
