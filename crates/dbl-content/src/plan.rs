//! From "I want this mod" to the list of files: the right version for the profile, and everything it
//! cannot do without.

use std::collections::{BTreeSet, VecDeque};

use dbl_download::Task;

use crate::known::Origin;
use crate::modrinth::{Modrinth, Version, VersionFile};
use crate::pack::is_allowed;
use crate::{names, ContentError, ContentResult};

/// Nobody needs this many at once; a circle of wrong entries must end somewhere.
const MAX_FILES: usize = 200;

/// What the files have to fit.
#[derive(Debug, Clone, Copy)]
pub struct Fit<'a> {
    /// As Modrinth names them (see [`crate::modrinth::loader_names`]). Empty: any.
    pub loaders: &'a [&'a str],
    pub minecraft: &'a str,
}

impl Fit<'_> {
    pub fn takes(&self, version: &Version) -> bool {
        (self.loaders.is_empty() || version.loaders.iter().any(|l| self.loaders.contains(&l.as_str())))
            && version.game_versions.iter().any(|m| m == self.minecraft)
    }
}

#[derive(Debug, Clone)]
pub struct Wanted {
    pub project: String,
    /// Exactly this one, instead of the newest fitting.
    pub version: Option<String>,
    /// Without a fitting version, for itself or for something it needs, it is only left out.
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub project: String,
    pub version: String,
    pub number: String,
    pub file: VersionFile,
    /// The project that needs it. `None`: asked for by the player.
    pub needed_by: Option<String>,
    /// Still without the name of the project.
    pub origin: Origin,
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub files: Vec<Planned>,
    /// Needed, but there is no version for this profile (project ids).
    pub impossible: Vec<String>,
    /// Do not get along with something that is there or comes along: pairs of project ids.
    pub conflicts: Vec<(String, String)>,
}

/// The newest one that is finished; before a test version one that is older but finished.
pub fn best(versions: &[Version]) -> Option<&Version> {
    versions.iter().find(|v| v.version_type == "release").or_else(|| versions.first())
}

/// A file that may be loaded: from an official server, with a checksum, under a name that stays in
/// its folder.
pub fn checked(file: &VersionFile) -> ContentResult<&VersionFile> {
    let hash_ok = file.hashes.sha512.len() == 128 && file.hashes.sha512.bytes().all(|b| b.is_ascii_hexdigit());
    let ok = hash_ok && is_allowed(&file.url) && names::is_plain(&file.filename) && !file.filename.starts_with('.');
    ok.then_some(file).ok_or_else(|| ContentError::BadFile(file.filename.chars().take(80).collect()))
}

/// The download of a file into a folder.
pub fn task(file: &VersionFile, dest: std::path::PathBuf) -> Task {
    Task::new(file.url.clone(), dest, file.hashes.sha1.clone(), Some(file.size)).with_sha512(file.hashes.sha512.clone())
}

/// Finds the files for all wishes. `there`: project ids that are installed already.
pub async fn plan(api: &Modrinth, fit: Fit<'_>, wanted: &[Wanted], there: &BTreeSet<String>) -> ContentResult<Plan> {
    let mut plan = Plan::default();
    let mut done = there.clone();
    let mut queue: VecDeque<(Wanted, Option<String>)> = wanted.iter().map(|w| (w.clone(), None)).collect();
    let mut not_with: Vec<(String, String)> = Vec::new();
    while let Some((want, needed_by)) = queue.pop_front() {
        if needed_by.is_some() && done.contains(&want.project) {
            continue;
        }
        let version = match &want.version {
            Some(id) => Some(api.version(id).await?),
            None => None,
        };
        // A mod can name the exact version it was made with; it may be for another Minecraft version.
        let fits = |v: &Version| {
            v.game_versions.iter().any(|g| g == fit.minecraft)
                && (fit.loaders.is_empty() || v.loaders.iter().any(|l| fit.loaders.contains(&l.as_str())))
        };
        let version = match version.filter(|v| needed_by.is_none() || fits(v)) {
            Some(v) => Some(v),
            None => match api.versions(&want.project, fit.loaders, &[fit.minecraft]).await {
                Ok(list) => best(&list).cloned(),
                Err(ContentError::Unknown) if needed_by.is_some() => None,
                Err(e) => return Err(e),
            },
        };
        let Some((version, file)) = version.as_ref().and_then(|v| Some((v, v.file()?))) else {
            if needed_by.is_none() && !want.optional {
                return Err(ContentError::NoVersion(want.project));
            }
            done.insert(want.project.clone());
            plan.impossible.push(want.project);
            continue;
        };
        if plan.files.iter().any(|p| p.project == version.project_id) {
            continue;
        }
        if plan.files.len() >= MAX_FILES {
            return Err(ContentError::BadPack("zu viele Dateien".into()));
        }
        done.insert(version.project_id.clone());
        for d in &version.dependencies {
            let Some(project) = d.project_id.clone() else { continue };
            match d.dependency_type.as_str() {
                "required" => queue.push_back((
                    Wanted { project, version: d.version_id.clone(), optional: false },
                    Some(version.project_id.clone()),
                )),
                "incompatible" => not_with.push((version.project_id.clone(), project)),
                _ => {}
            }
        }
        plan.files.push(Planned {
            project: version.project_id.clone(),
            version: version.id.clone(),
            number: version.version_number.clone(),
            file: checked(file)?.clone(),
            needed_by,
            origin: Origin::new(version, None),
        });
    }
    leave_out(&mut plan, wanted);
    let comes = |id: &String| done.contains(id) && !plan.impossible.contains(id);
    plan.conflicts = not_with.into_iter().filter(|(one, other)| comes(one) && comes(other)).collect();
    Ok(plan)
}

/// The game does not start with a mod that lacks something: nobody chose the optional ones one by one,
/// so they stay out. What another mod needs of them stays.
fn leave_out(plan: &mut Plan, wanted: &[Wanted]) {
    let optional = |f: &Planned| f.needed_by.is_none() && wanted.iter().any(|w| w.optional && w.project == f.project);
    while let Some(i) =
        plan.files.iter().position(|f| optional(f) && f.origin.needs.iter().any(|n| plan.impossible.contains(n)))
    {
        let out = plan.files.remove(i);
        plan.impossible.push(out.project);
    }
}
