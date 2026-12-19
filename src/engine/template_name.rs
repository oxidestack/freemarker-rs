//! `TemplateNameFormat.DEFAULT_2_3_0` (`freemarker/cache/TemplateNameFormat.java`), the template name format of
//! every `incompatible_improvements` below 2.4.0, Keycloak's among them: how a relative name in `#include`,
//! `#import`, `.get_optional_template` and `?absolute_template_name` becomes a root-based one, and how the template
//! cache normalizes it before the lookup.
//!
//! `DEFAULT_2_4_0` is not ported: it is selected only by the `template_name_format` setting, which Keycloak never sets
//! and a template cannot set.

use crate::lexer::jquote;

/// `MalformedTemplateNameException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalformedTemplateName {
    /// `getTemplateName()`.
    pub template_name: String,
    /// `getMalformednessDescription()`.
    pub malformedness_description: String,
}

impl MalformedTemplateName {
    fn new(template_name: &str, malformedness_description: &str) -> MalformedTemplateName {
        MalformedTemplateName {
            template_name: template_name.to_string(),
            malformedness_description: malformedness_description.to_string(),
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> String {
        format!("Malformed template name, {}: {}", jquote(&self.template_name), self.malformedness_description)
    }
}

impl std::fmt::Display for MalformedTemplateName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

/// `toRootBasedName(baseName, targetName)`: `targetName` resolved against `baseName` (a directory when it ends with
/// `/`, else its parent directory); not normalized.
pub fn to_root_based_name(base_name: &str, target_name: &str) -> String {
    if java_index_of(target_name, "://") > 0 {
        target_name.to_string()
    } else if let Some(rest) = target_name.strip_prefix('/') {
        let scheme_sep_idx = java_index_of(base_name, "://");
        if scheme_sep_idx > 0 {
            format!("{}{}", &base_name[..scheme_sep_idx as usize + 2], target_name)
        } else {
            rest.to_string()
        }
    } else {
        let base = if base_name.ends_with('/') {
            base_name
        } else {
            match base_name.rfind('/') {
                Some(i) => &base_name[..=i],
                None => "",
            }
        };
        format!("{base}{target_name}")
    }
}

/// `normalizeRootBasedName(name)`: the legacy algorithm, `/../` steps first (backing out of the root is an error),
/// then `/./` steps, then one leading `/` dropped. It doesn't know schemes, `*` steps or a terminating `/..`, so
/// `a/./../c` becomes `a/c`, `a/b/*/../foo` becomes `a/b/foo` and `../../foo` becomes `foo` (FreeMarker's documented
/// bugs, kept for backward compatibility).
pub fn normalize_root_based_name(name: &str) -> Result<String, MalformedTemplateName> {
    // Disallow 0 for security reasons.
    if name.contains('\u{0}') {
        return Err(MalformedTemplateName::new(name, "Null character (\\u0000) in the name; possible attack attempt"));
    }
    let root_leaving = || MalformedTemplateName::new(name, "Backing out from the root directory is not allowed");
    let mut path = name.to_string();
    loop {
        let parent_dir_path_loc = java_index_of(&path, "/../");
        if parent_dir_path_loc == 0 {
            // If it starts with /../, then it reaches outside the template root.
            return Err(root_leaving());
        }
        if parent_dir_path_loc == -1 {
            if path.starts_with("../") {
                return Err(root_leaving());
            }
            break;
        }
        let loc = parent_dir_path_loc as usize;
        // `path.lastIndexOf('/', parentDirPathLoc - 1)`.
        let previous_slash_loc = path[..loc].rfind('/');
        let keep = previous_slash_loc.map_or(0, |i| i + 1);
        path = format!("{}{}", &path[..keep], &path[loc + "/../".len()..]);
    }
    loop {
        let current_dir_path_loc = java_index_of(&path, "/./");
        if current_dir_path_loc == -1 {
            if let Some(rest) = path.strip_prefix("./") {
                path = rest.to_string();
            }
            break;
        }
        let loc = current_dir_path_loc as usize;
        path = format!("{}{}", &path[..loc], &path[loc + "/./".len() - 1..]);
    }
    // Editing can leave us with a leading slash; strip it.
    if path.len() > 1 && path.starts_with('/') {
        path.remove(0);
    }
    Ok(path)
}

/// `rootBasedNameToAbsoluteName(name)`: a `/` prepended unless the name has a scheme (`://` after its first
/// character) or already starts with `/`.
pub fn root_based_name_to_absolute_name(name: &str) -> String {
    if java_index_of(name, "://") > 0 || name.starts_with('/') {
        return name.to_string();
    }
    format!("/{name}")
}

/// `String.indexOf(s)` (-1 when missing); every needle here is ASCII, so byte offsets are what the slicing needs.
fn java_index_of(haystack: &str, needle: &str) -> isize {
    haystack.find(needle).map_or(-1, |i| i as isize)
}
