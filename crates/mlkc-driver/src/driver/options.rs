//! What a host configures: what debug information a module carries, and how hard the
//! pipeline optimizes ([ADR-0025], [ADR-0042]).
//!
//! The options are an input of the driver: a host pushes them like text, the driver versions
//! them, and what is built under them is a function of them ([ADR-0008]). A push that
//! changes them invalidates what read them, and a push that does not leaves everything where it
//! was.
//!
//! [adr-0008]: ../../docs/adr/0008-compiler-driver.md
//! [adr-0025]: ../../docs/adr/0025-debug-information-formats.md
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

pub use mlkc_codegen_wasm::DebugInfo;
use mlkc_codegen_wasm::Lowering;
use mlkc_mir_opt::{InlineBudget, Pass as MirPass};

/// What a host asks the pipeline for ([ADR-0025], [ADR-0042]).
///
/// [adr-0025]: ../../docs/adr/0025-debug-information-formats.md
/// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// What debug information the assembled modules carry ([`DebugInfo`]).
    pub debug: DebugInfo,
    /// How hard the passes try to make the program small and fast ([`OptLevel`]).
    pub opt: OptLevel,
    /// The passes this host turns on in addition to the level's set.
    pub enable: Optimizations,
    /// The passes this host turns off from the level's set.
    pub disable: Optimizations,
}

impl Options {
    /// The options of a level with no pass overridden.
    pub const fn new(debug: DebugInfo, opt: OptLevel) -> Self {
        Self {
            debug,
            opt,
            enable: Optimizations::empty(),
            disable: Optimizations::empty(),
        }
    }

    /// The passes the pipeline runs: the level's set, and what the host added or removed.
    pub fn effective(self) -> Optimizations {
        self.opt
            .passes()
            .union(self.enable)
            .difference(self.disable)
    }

    /// Whether the pipeline runs one pass.
    pub fn enables(self, optimization: Optimization) -> bool {
        self.effective().contains(optimization)
    }

    /// The MIR passes the level and the overrides enable, in the order the driver runs them.
    pub fn mir_passes(self) -> Vec<MirPass> {
        let effective = self.effective();

        MirPass::ALL
            .into_iter()
            .filter(|pass| Optimization::from_mir(*pass).is_some_and(|it| effective.contains(it)))
            .collect()
    }

    /// The MIR passes a slot is keyed by: the enabled ones and no others.
    pub fn mir_optimizations(self) -> Optimizations {
        let mut set = Optimizations::empty();

        for pass in MirPass::ALL {
            if let Some(optimization) = Optimization::from_mir(pass)
                && self.enables(optimization)
            {
                set = set.with(optimization);
            }
        }

        set
    }

    /// The Thin-LTO passes a slot is keyed by: the enabled ones and no others.
    pub fn thin_lto_optimizations(self) -> Optimizations {
        let mut set = Optimizations::empty();

        for optimization in [
            Optimization::Purity,
            Optimization::Inline,
            Optimization::Reachability,
        ] {
            if self.enables(optimization) {
                set = set.with(optimization);
            }
        }

        set
    }

    /// What the backend's optional passes do for one body ([ADR-0042]).
    ///
    /// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
    pub fn lowering(self) -> Lowering {
        let effective = self.effective();

        Lowering {
            const_fold: effective.contains(Optimization::LirConstFold),
            devirtualize: effective.contains(Optimization::LirDevirtualize),
            dce: effective.contains(Optimization::LirDce),
        }
    }

    /// How much the inliner may grow a caller.
    ///
    /// The budget follows the level; a host that turns `inline` on at a level that does not
    /// carry it gets the budget of the level that does, which is [`OptLevel::O2`].
    pub fn inline_budget(self) -> InlineBudget {
        match self.opt {
            OptLevel::O0 | OptLevel::O1 | OptLevel::O2 => OptLevel::O2.inline_budget(),
            OptLevel::O3 => OptLevel::O3.inline_budget(),
        }
    }
}

/// How hard the pipeline optimizes a program ([ADR-0042]).
///
/// The level is a preset of the named passes; a host that wants one pass alone names it
/// through [`Options::enable`] and leaves the level at [`OptLevel::O0`]. The passes the
/// pipeline needs to be correct --- selection, collapsing, structuring, and allocation --- run
/// at every level ([ADR-0022]).
///
/// [adr-0022]: ../../docs/adr/0022-wasm-lir.md
/// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum OptLevel {
    /// The passes the pipeline needs to be correct, and no optimization.
    #[default]
    O0,
    /// The per-body passes of MIR and the representation passes of the LIR.
    O1,
    /// `O1` and the Thin-LTO phase: purity, inlining, and reachability.
    O2,
    /// `O2` with a larger inlining budget.
    O3,
}

impl OptLevel {
    /// Every level, from the one that runs nothing optional to the one that inlines most.
    pub const ALL: [OptLevel; 4] = [OptLevel::O0, OptLevel::O1, OptLevel::O2, OptLevel::O3];

    /// The name a host writes and a diagnostic reads.
    pub const fn name(self) -> &'static str {
        match self {
            OptLevel::O0 => "O0",
            OptLevel::O1 => "O1",
            OptLevel::O2 => "O2",
            OptLevel::O3 => "O3",
        }
    }

    /// The level a name stands for, accepting the words the host API used before levels.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "O0" | "none" => Some(OptLevel::O0),
            "O1" => Some(OptLevel::O1),
            "O2" => Some(OptLevel::O2),
            "O3" | "full" => Some(OptLevel::O3),
            _ => None,
        }
    }

    /// The passes the level enables.
    pub const fn passes(self) -> Optimizations {
        match self {
            OptLevel::O0 => Optimizations::empty(),
            OptLevel::O1 => {
                Optimizations::of(&[
                    Optimization::CopyProp,
                    Optimization::ConstFold,
                    Optimization::SimplifyCfg,
                    Optimization::Devirtualize,
                    Optimization::Dce,
                    Optimization::LirConstFold,
                    Optimization::LirDevirtualize,
                    Optimization::LirDce,
                ])
            },
            OptLevel::O2 | OptLevel::O3 => {
                Optimizations::of(&[
                    Optimization::CopyProp,
                    Optimization::ConstFold,
                    Optimization::SimplifyCfg,
                    Optimization::Devirtualize,
                    Optimization::Dce,
                    Optimization::Purity,
                    Optimization::Inline,
                    Optimization::Reachability,
                    Optimization::LirConstFold,
                    Optimization::LirDevirtualize,
                    Optimization::LirDce,
                ])
            },
        }
    }

    /// How much the inliner may grow a caller at this level.
    pub const fn inline_budget(self) -> InlineBudget {
        match self {
            OptLevel::O3 => {
                InlineBudget {
                    max_statements: 32,
                    max_blocks: 8,
                    max_growth: 256,
                }
            },
            OptLevel::O0 | OptLevel::O1 | OptLevel::O2 => {
                InlineBudget {
                    max_statements: 12,
                    max_blocks: 4,
                    max_growth: 64,
                }
            },
        }
    }
}

/// One optimizing pass a host can name ([ADR-0042]).
///
/// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum Optimization {
    /// Replace a value defined as a copy or a constant by what it copies.
    CopyProp,
    /// Evaluate a MIR operator over constants.
    ConstFold,
    /// Remove unreachable blocks and simplify the graph.
    SimplifyCfg,
    /// Replace a call through a known dictionary by a call of its function value.
    Devirtualize,
    /// Remove the pure MIR definitions nothing reads.
    Dce,
    /// Prove which functions cannot be observed.
    Purity,
    /// Inline a direct call of a small function.
    Inline,
    /// Mark the functions a program can call.
    Reachability,
    /// Fold the target's instructions over constants.
    LirConstFold,
    /// Call a function the body's own closure names directly.
    LirDevirtualize,
    /// Remove the pure LIR instructions nothing reads.
    LirDce,
}

impl Optimization {
    /// Every optimization, in the order the driver runs the stages.
    pub const ALL: [Optimization; 11] = [
        Optimization::CopyProp,
        Optimization::ConstFold,
        Optimization::SimplifyCfg,
        Optimization::Devirtualize,
        Optimization::Dce,
        Optimization::Purity,
        Optimization::Inline,
        Optimization::Reachability,
        Optimization::LirConstFold,
        Optimization::LirDevirtualize,
        Optimization::LirDce,
    ];

    /// The name a host writes.
    pub const fn name(self) -> &'static str {
        match self {
            Optimization::CopyProp => "copy-prop",
            Optimization::ConstFold => "const-fold",
            Optimization::SimplifyCfg => "simplify-cfg",
            Optimization::Devirtualize => "devirtualize",
            Optimization::Dce => "dce",
            Optimization::Purity => "purity",
            Optimization::Inline => "inline",
            Optimization::Reachability => "reachability",
            Optimization::LirConstFold => "lir-const-fold",
            Optimization::LirDevirtualize => "lir-devirtualize",
            Optimization::LirDce => "lir-dce",
        }
    }

    /// The optimization a name stands for.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|optimization| optimization.name() == name)
    }

    /// The MIR pass this optimization is, if it is one.
    pub const fn mir_pass(self) -> Option<MirPass> {
        match self {
            Optimization::CopyProp => Some(MirPass::CopyProp),
            Optimization::ConstFold => Some(MirPass::ConstFold),
            Optimization::SimplifyCfg => Some(MirPass::SimplifyCfg),
            Optimization::Devirtualize => Some(MirPass::Devirtualize),
            Optimization::Dce => Some(MirPass::Dce),
            Optimization::Purity
            | Optimization::Inline
            | Optimization::Reachability
            | Optimization::LirConstFold
            | Optimization::LirDevirtualize
            | Optimization::LirDce => None,
        }
    }

    /// The optimization a MIR pass is.
    pub const fn from_mir(pass: MirPass) -> Option<Self> {
        match pass {
            MirPass::CopyProp => Some(Optimization::CopyProp),
            MirPass::ConstFold => Some(Optimization::ConstFold),
            MirPass::SimplifyCfg => Some(Optimization::SimplifyCfg),
            MirPass::Devirtualize => Some(Optimization::Devirtualize),
            MirPass::Dce => Some(Optimization::Dce),
        }
    }

    /// The bit of this optimization in a set.
    const fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// A set of the optimizations a host selected ([ADR-0042]).
///
/// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Optimizations(u16);

impl Optimizations {
    /// No optimization at all.
    pub const fn empty() -> Self {
        Self(0)
    }

    /// The set of the listed optimizations.
    pub const fn of(optimizations: &[Optimization]) -> Self {
        let mut set = Self(0);
        let mut index = 0;

        while index < optimizations.len() {
            set = set.with(optimizations[index]);
            index += 1;
        }

        set
    }

    /// Whether the set holds one optimization.
    pub const fn contains(self, optimization: Optimization) -> bool {
        self.0 & optimization.bit() != 0
    }

    /// The set with one more optimization.
    pub const fn with(self, optimization: Optimization) -> Self {
        Self(self.0 | optimization.bit())
    }

    /// The set without one optimization.
    pub const fn without(self, optimization: Optimization) -> Self {
        Self(self.0 & !optimization.bit())
    }

    /// Both sets together.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// This set without the other one.
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Every optimization of the set, in the order [`Optimization::ALL`] lists them.
    pub fn iter(self) -> impl Iterator<Item = Optimization> {
        Optimization::ALL
            .into_iter()
            .filter(move |optimization| self.contains(*optimization))
    }
}

#[cfg(test)]
mod tests {
    use super::{OptLevel, Optimization, Optimizations, Options};

    #[test]
    fn a_level_is_a_preset_and_an_override_moves_one_pass() {
        let level = OptLevel::O1;
        let overrides = Options {
            opt: level,
            enable: Optimizations::empty().with(Optimization::Inline),
            disable: Optimizations::empty().with(Optimization::Dce),
            ..Options::default()
        };

        assert!(!level.passes().contains(Optimization::Inline));
        assert!(level.passes().contains(Optimization::Dce));
        assert!(overrides.enables(Optimization::Inline));
        assert!(!overrides.enables(Optimization::Dce));
    }

    #[test]
    fn a_level_and_its_name_agree() {
        for level in OptLevel::ALL {
            assert_eq!(OptLevel::parse(level.name()), Some(level));
        }

        assert_eq!(OptLevel::parse("none"), Some(OptLevel::O0));
        assert_eq!(OptLevel::parse("full"), Some(OptLevel::O3));
        assert_eq!(OptLevel::parse("O9"), None);
    }

    #[test]
    fn every_optimization_has_a_name_and_parses_back() {
        for optimization in Optimization::ALL {
            assert_eq!(Optimization::parse(optimization.name()), Some(optimization));
        }
    }
}
