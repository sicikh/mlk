//! The harness of the optimization suites.
//!
//! A fixture of the corpus ([`mlkc_fixture`]) is compiled by the driver --- a dev-dependency of
//! this crate --- with the optimization level the suite names, and the snapshot holds the MIR
//! the passes left: every body of the project, in the SSA form with the Thin-LTO phase and the
//! MIR passes applied ([ADR-0042]). Every other stage has a suite in the crate that owns it.
//!
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

// The file is a harness of the suite, and cargo compiles it as a test target of its own as
// well: in that target nothing calls it, which is what the allowance is for.
#![allow(
    dead_code,
    reason = "the harness is a test target of its own, where nothing calls it"
)]

use std::fmt::Write as _;

use mlkc_driver::{DebugInfo, Driver, OptLevel, Options};
use mlkc_fixture::Module;
use mlkc_hir_def::{ModuleId, Name, ProjectData, ProjectId};
use mlkc_vfs::VfsPath;

/// The directory of the snapshots, relative to the file that asserts them.
pub(crate) const SPECS_DIR: &str = "specs";

/// The name of the project every fixture is compiled as.
const PROJECT: &str = "app";

/// Runs the fixture at `fixture` at `level`, and checks the optimized MIR against its snapshot.
pub(crate) fn run(fixture: &str, level: OptLevel) {
    let modules = mlkc_fixture::read(fixture);
    let (mut driver, project) = project(&modules, level);

    let index = driver
        .module_index(&project)
        .expect("a fixture to be a project the driver holds");

    let mut snapshot = String::new();

    for (path, module) in index.iter() {
        let path = path.iter().map(Name::as_str).collect::<Vec<_>>().join("::");

        writeln!(snapshot, "## `project::{path}`").expect("writing to a string to never fail");
        snapshot.push('\n');

        let lowered = driver
            .lower(module.0)
            .expect("a module of a fixture to be lowered");

        for body in lowered.bodies() {
            writeln!(snapshot, "`{:?}`", body.owner().item)
                .expect("writing to a string to never fail");
            snapshot.push('\n');

            let Some(mir) = driver.mir_opt(body.owner()) else {
                snapshot.push_str("Not lowered: the front end reported a mistake.\n\n");
                continue;
            };

            snapshot.push_str("```\n");

            for body in mir.iter() {
                snapshot.push_str(&mlkc_mir::dump::body(body));
            }

            snapshot.push_str("```\n\n");
        }
    }

    if let Some(report) = driver.ice() {
        panic!("the driver bugged:\n{report}");
    }

    insta::with_settings!({
        prepend_module_to_snapshot => false,
        snapshot_path => SPECS_DIR,
    }, {
        insta::assert_snapshot!(format!("{fixture}-{}", level.name()), snapshot);
    });
}

/// The driver a fixture is compiled by: the standard library, the project that depends on it,
/// the modules of the fixture, and the optimization level.
fn project(modules: &[Module], level: OptLevel) -> (Driver, ProjectId) {
    let mut driver = Driver::new();
    driver.use_std();
    driver.set_options(Options::new(DebugInfo::None, level));

    let project = ProjectId::new(PROJECT);
    let mut data = ProjectData::default();
    data.dependencies.insert(
        Name::new(mlkc_stdlib::PROJECT),
        ProjectId::new(mlkc_stdlib::PROJECT),
    );
    driver.set_project(project.clone(), data);

    for module in modules {
        let path = VfsPath::new_virtual_path(module.place.clone());
        driver.set_file_text(path.clone(), Some(module.source.clone()));

        let file = driver
            .file_id(&path)
            .expect("a module of a fixture to be pushed");
        driver.set_module_project(ModuleId(file), project.clone());
    }

    (driver, project)
}
