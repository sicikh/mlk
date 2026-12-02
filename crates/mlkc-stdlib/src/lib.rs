//! The standard library of the language: the sources of it, and the values that describe it.
//!
//! The library is written in MLK like any other code and lives in the repository under
//! `library`, one directory per project of it: a person reads and reviews it there, and this
//! crate is the compiler's copy of it, taken when the compiler is built ([`modules`]).
//!
//! What the library *is* --- the project it forms, the imports it gives its own modules without
//! them writing them, and the path the compiler keeps a module under --- is written here once.
//!
//! A module may belong to a platform: the common modules are on every platform, and the
//! `native` and `browser` modules are added when a host asks for the library of the platform it
//! runs on. A platform is therefore a set of modules a host records, and not a mode of the
//! compiler: a parse and a check of a common module are the same wherever it runs.
//!
//! Nothing here drives a compiler: the driver depends on this crate, records the library when
//! its host asks for it, and hands the files over. A host of the compiler reads none of what is
//! written here, and cannot spell the library another way.

use mlkc_hir_def::{Name, PlainPath, Prelude, ProjectData};
use mlkc_vfs::VfsPath;

/// The name of the project the standard library is.
///
/// It is the name a path of another project roots at --- the prelude of the language names
/// `std::prelude::Int` --- while the modules of the library itself name their project with the
/// keyword `project`, the one a module knows of itself without a manifest ([`PlainPath`]).
pub const PROJECT: &str = "std";

/// The name of the module that declares the names of the language.
///
/// The other modules of the library name what it declares, and the prelude of the language
/// names it: `std::prelude::Int` is a name of this module, re-exported ([`prelude`]).
pub const CORE: &str = "core";

/// The name of the module that declares what a program says to the world outside it.
///
/// The functions declared `#[extern]` are implemented by a host, and the functions declared
/// `#[expect]` are implemented by the module of the platform the host selected.
pub const RUNTIME: &str = "runtime";

/// The platform a host runs a program on.
///
/// The library has a module set for every platform: the common modules are on both, and the
/// actual implementations and the platform-only modules are added by the platform. The
/// compiler knows no platform: a host asks for the modules of one, and what it records is what
/// the program is compiled against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    /// A program that runs as a process outside a browser.
    Native,
    /// A program that runs in a browser.
    Browser,
}

impl Platform {
    /// The name the platform is written by: `native` or `browser`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Browser => "browser",
        }
    }
}

/// One module of the standard library.
#[derive(Debug, Clone, Copy)]
pub struct Module {
    /// The name of the module within its project: `core`, `runtime::native`.
    ///
    /// A module is the file of that name with `.mlk` after it, under the directory of the
    /// library: the name is what a path of the library writes, and the file is where a person
    /// reads it.
    pub name: &'static str,

    /// The source of the module, as it stands in the repository.
    pub source: &'static str,

    /// The platform the module belongs to, or `None` when it is a module of every platform.
    pub platform: Option<Platform>,
}

impl Module {
    /// The path of the module under the directory of the library: `runtime/native.mlk`.
    pub fn file(&self) -> String {
        format!("{}.mlk", self.name.replace("::", "/"))
    }
}

/// The modules of the standard library for `platform`, in the order they are read.
///
/// The common modules come first, and the modules of the platform after them.
pub fn modules(platform: Platform) -> Vec<Module> {
    ALL.iter()
        .copied()
        .filter(|module| module.platform.is_none_or(|held| held == platform))
        .collect()
}

/// Every module of the library, on every platform.
pub const ALL: &[Module] = &[
    Module {
        name: CORE,
        source: include_str!("../../../library/std/core.mlk"),
        platform: None,
    },
    Module {
        name: "ops",
        source: include_str!("../../../library/std/ops.mlk"),
        platform: None,
    },
    Module {
        name: "containers",
        source: include_str!("../../../library/std/containers.mlk"),
        platform: None,
    },
    Module {
        name: "string",
        source: include_str!("../../../library/std/string.mlk"),
        platform: None,
    },
    Module {
        name: RUNTIME,
        source: include_str!("../../../library/std/runtime.mlk"),
        platform: None,
    },
    Module {
        name: "prelude",
        source: include_str!("../../../library/std/prelude.mlk"),
        platform: None,
    },
    Module {
        name: "runtime::native",
        source: include_str!("../../../library/std/runtime/native.mlk"),
        platform: Some(Platform::Native),
    },
    Module {
        name: "runtime::browser",
        source: include_str!("../../../library/std/runtime/browser.mlk"),
        platform: Some(Platform::Browser),
    },
    Module {
        name: "browser",
        source: include_str!("../../../library/std/browser.mlk"),
        platform: Some(Platform::Browser),
    },
];

/// The imports the library gives its own modules without them writing them.
///
/// The names of the language are declared *by* the library, so the library cannot be compiled
/// with the prelude of the language: it is read with a prelude that names its own modules
/// ([ADR-0011]). The modules of the library refuse the prelude as a whole and import what they
/// name explicitly, so what this prelude holds is what a module of the library that uses the
/// names will be given, and the list is the prelude of the library all the same.
///
/// [ADR-0011]: ../../docs/adr/0011-module-prelude.md
pub fn prelude() -> Prelude {
    Prelude::from_paths([
        PlainPath::from_segments([Name::new("project"), Name::new(CORE), Name::new("Int")]),
        PlainPath::from_segments([Name::new("project"), Name::new(CORE), Name::new("Unit")]),
        PlainPath::from_segments([Name::new("project"), Name::new(CORE), Name::new("String")]),
        PlainPath::from_segments([Name::new("project"), Name::new(CORE), Name::new("Bool")]),
    ])
}

/// What the library is as a project.
pub fn project() -> ProjectData {
    ProjectData {
        prelude: prelude(),
        ..ProjectData::default()
    }
}

/// The path a module of the library is kept under in a driver.
///
/// The library is not a directory of a repository that a compiler reads: it is the compiler's
/// own, so the path is a name the compiler gives --- one directory for the library, and one file
/// per module of it --- and every host sees the library under the same one.
pub fn path(module: &Module) -> VfsPath {
    VfsPath::new_virtual_path(format!("/{PROJECT}/{}", module.file()))
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, fs, path::Path};

    use super::{ALL, PROJECT, Platform, modules, path, prelude};

    /// The modules of the library are the files of it: a file a person adds to `library/std` is
    /// a module of the library, and a module that names a file nothing writes is not one.
    ///
    /// The list of modules is written by hand --- it is where a module is named --- and this is
    /// what keeps it and the directory of the library from drifting apart. Every file is a
    /// module of some platform, so the union over the platforms is the whole directory.
    #[test]
    fn the_library_is_the_files_of_the_library() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../library")
            .join(PROJECT);

        let files = files_under(&directory);
        let named: BTreeSet<String> = ALL.iter().map(super::Module::file).collect();
        let named: Vec<String> = named.into_iter().collect();

        assert_eq!(files, named, "the files of {}", directory.display());
    }

    /// The files under `directory`, by their path under it, with `/` between the segments.
    fn files_under(directory: &Path) -> Vec<String> {
        fn collect(root: &Path, at: &Path, files: &mut Vec<String>) {
            for entry in fs::read_dir(at).expect("the directory of the library to be readable") {
                let path = entry
                    .expect("an entry of the library to be readable")
                    .path();

                if path.is_dir() {
                    collect(root, &path, files);
                    continue;
                }

                let name = path
                    .strip_prefix(root)
                    .expect("a path under the directory of the library")
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/");

                files.push(name);
            }
        }

        let mut files = Vec::new();
        collect(directory, directory, &mut files);
        files.sort();

        files
    }

    #[test]
    fn a_module_of_the_library_is_a_file_of_a_directory_of_its_own() {
        let named: Vec<_> = modules(Platform::Native)
            .iter()
            .map(path)
            .map(|path| path.to_string())
            .collect();

        assert_eq!(named, [
            "/std/core.mlk",
            "/std/ops.mlk",
            "/std/containers.mlk",
            "/std/string.mlk",
            "/std/runtime.mlk",
            "/std/prelude.mlk",
            "/std/runtime/native.mlk",
        ]);

        let browser: Vec<_> = modules(Platform::Browser)
            .iter()
            .map(path)
            .map(|path| path.to_string())
            .collect();

        assert_eq!(browser, [
            "/std/core.mlk",
            "/std/ops.mlk",
            "/std/containers.mlk",
            "/std/string.mlk",
            "/std/runtime.mlk",
            "/std/prelude.mlk",
            "/std/runtime/browser.mlk",
            "/std/browser.mlk",
        ]);
    }

    #[test]
    fn the_prelude_of_the_library_names_the_modules_of_the_library() {
        let prelude = prelude();
        let imports = prelude.imports();
        let named: Vec<_> = imports
            .iter()
            .map(|import| import.name().as_str().to_owned())
            .collect();

        assert_eq!(named, ["Int", "Unit", "String", "Bool"]);
        assert_eq!(imports[0].path().to_string(), "project::core::Int");
        assert_eq!(imports[1].path().to_string(), "project::core::Unit");
        assert_eq!(imports[2].path().to_string(), "project::core::String");
        assert_eq!(imports[3].path().to_string(), "project::core::Bool");
    }
}
