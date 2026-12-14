use serde::{Deserialize, Serialize};

/// A single test case
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct Case {
    pub name: String,
    pub triple: String,
    #[serde(default)]
    pub disabled: bool,
    pub program: Program,
    /// ISA mode (e.g. ARM vs. Thumb). 0 for architectures without modes.
    pub isa_mode: Option<u8>,
    /// Optional instruction limit. Useful for programs that loop forever.
    pub icount_limit: Option<u64>,
    /// Whether to require that the JIT compiled the entry point (wasm only).
    pub check_jit: bool,
    /// One or more independent setup/expect runs of the same program.
    pub runs: Vec<Run>,
    /// the user lops required to run this test
    pub user_ops: Vec<UserOp>,
}

impl Case {
    pub fn elf_file(&self) -> &'static str {
        match self.program {
            Program::Elf(_) | Program::Raw(_) => "test.elf",
        }
    }
}

/// A single setup/expect pair for a case.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct Run {
    pub start_registers: Vec<RegisterValue>,
    pub start_memory: Vec<MemoryValue>,

    pub expected_exit: ExitExpect,
    pub expected_registers: Vec<RegisterValue>,
    pub expected_memory: Vec<MemoryValue>,
}

/// The guest program for a case.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum Program {
    /// An ELF file, relative to the crate root.
    Elf(ElfOptions),
    /// Raw machine code mapped at `base`.
    Raw(MemoryValue),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct ElfOptions {
    /// How to build the ELF from source, if it is not checked in.
    pub build: BuildKind,
    /// if the ELF should include writable access to the .text
    #[serde(default)]
    pub writable_text: bool,
}

/// The expected VM exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum ExitExpect {
    /// The program finished, either with `Halt` or an invalid instruction (e.g. `ud2`).
    Terminated,
    Halt,
    InvalidInstruction,
    InstructionLimit,
    /// The program issued a system call (e.g. the `ecall` used by riscv-tests to report
    /// pass/fail). The actual verdict is checked through the register expectations.
    Syscall,
}

/// Build configuration for a case compiled from source.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct BuildFile {
    pub kind: BuildKind,
    pub compiler: Option<String>,
    pub target: Option<String>,
    pub flags: Vec<String>,
    pub emulation: Option<String>,
    pub crt0: Option<String>,
    pub qemu_dir: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum BuildKindOld {
    /// i686 `test.S` cases
    Asm,
    /// imported QEMU `test.c` cases.
    Qemu,
    RiscVTests,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum BuildKind {
    /// i686 `test.S` cases
    I686(String),
    /// imported QEMU `test.c` cases.
    Qemu(QemuCompileOptions),
    RiscVTests(RiscVCompileOptions),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct QemuCompileOptions {
    #[serde(default)]
    pub compiler: Compiler,
    pub target: QemuTarget,
    /// Source file to compile, relative to the case directory. Defaults to `test.c`.
    ///
    /// This lets several cases (e.g. one per architecture) share a single portable source file.
    #[serde(default)]
    pub source: Option<String>,
    /// Extra compiler flags appended after the target's default flags.
    #[serde(default)]
    pub extra_flags: Vec<String>,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum Compiler {
    #[default]
    Clang,
    Gcc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct RiscVCompileOptions {
    pub word_size: CpuWordSize,
    pub features: RiscVFeatures,
}

impl RiscVCompileOptions {
    pub fn target(&self) -> &'static str {
        match self.word_size {
            CpuWordSize::B32 => "riscv32-unknown-elf",
            CpuWordSize::B64 => "riscv64-unknown-elf",
        }
    }

    pub fn flags(&self) -> impl Iterator<Item = String> {
        let march = match self.word_size {
            CpuWordSize::B32 => "-march=rv32",
            CpuWordSize::B64 => "-march=rv64",
        };
        let flags = self.attrs();
        [format!("{march}{flags}")].into_iter()
    }

    pub fn attrs(&self) -> String {
        format!(
            "{}{}{}{}{}{}{}",
            if self.features.i { "i" } else { "" },
            if self.features.m { "m" } else { "" },
            if self.features.a { "a" } else { "" },
            if self.features.f { "f" } else { "" },
            if self.features.d { "d" } else { "" },
            if self.features.c { "c" } else { "" },
            if self.features.v { "v" } else { "" },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum CpuWordSize {
    B32,
    B64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct RiscVFeatures {
    #[serde(default)]
    pub i: bool,
    #[serde(default)]
    pub m: bool,
    #[serde(default)]
    pub a: bool,
    #[serde(default)]
    pub f: bool,
    #[serde(default)]
    pub d: bool,
    #[serde(default)]
    pub c: bool,
    #[serde(default)]
    pub v: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum QemuTarget {
    X86(X86CompileOptions),
    Arm,
    AArch64(AArchCompileOptions),
    RiscV(RiscVCompileOptions),
    PowerPC,
}

impl QemuCompileOptions {
    pub fn target(&self) -> &'static str {
        match &self.target {
            QemuTarget::X86(X86CompileOptions {
                word_size: CpuWordSize::B32,
                ..
            }) => "x86-unknown-none",
            QemuTarget::X86(X86CompileOptions {
                word_size: CpuWordSize::B64,
                ..
            }) => "x86_64-unknown-none",
            QemuTarget::Arm => "armv7a-none-eabi",
            QemuTarget::AArch64(_) => "aarch64-unknown-none",
            QemuTarget::RiscV(RiscVCompileOptions {
                word_size: CpuWordSize::B64,
                features: _,
            }) => "riscv64-unknown-none-elf",
            QemuTarget::RiscV(RiscVCompileOptions {
                word_size: CpuWordSize::B32,
                features: _,
            }) => "riscv32-unknown-none-elf",
            QemuTarget::PowerPC => "powerpc64-unknown-none",
        }
    }

    pub fn crt0(&self) -> &'static str {
        match &self.target {
            QemuTarget::X86(X86CompileOptions {
                word_size: CpuWordSize::B32,
                ..
            }) => "crt0-i386.S",
            QemuTarget::X86(X86CompileOptions {
                word_size: CpuWordSize::B64,
                ..
            }) => "crt0-x86_64.S",
            QemuTarget::Arm => "crt0-arm.S",
            QemuTarget::AArch64(_) => "crt0-aarch64.S",
            QemuTarget::RiscV(RiscVCompileOptions {
                word_size: CpuWordSize::B64,
                features: _,
            }) => "crt0-riscv64.S",
            QemuTarget::RiscV(RiscVCompileOptions {
                word_size: CpuWordSize::B32,
                features: _,
            }) => "crt0-riscv32.S",
            QemuTarget::PowerPC => "crt0-ppc64.S",
        }
    }

    pub fn out_file(&self) -> &'static str {
        match &self.target {
            QemuTarget::X86(X86CompileOptions {
                word_size: CpuWordSize::B32,
                ..
            }) => "elf_i386",
            QemuTarget::X86(X86CompileOptions {
                word_size: CpuWordSize::B64,
                ..
            }) => "elf_x86_64",
            QemuTarget::Arm => "armelf",
            QemuTarget::AArch64(_) => "aarch64elf",
            QemuTarget::RiscV(RiscVCompileOptions {
                word_size: CpuWordSize::B64,
                features: _,
            }) => "elf64lriscv",
            QemuTarget::RiscV(RiscVCompileOptions {
                word_size: CpuWordSize::B32,
                features: _,
            }) => "elf32lriscv",
            QemuTarget::PowerPC => "elf64ppc",
        }
    }

    pub fn flags(&self) -> Vec<String> {
        match &self.target {
            QemuTarget::X86(options) => options.flags().map(|x| x.into()).collect(),
            QemuTarget::Arm => vec!["-marm".into()],
            QemuTarget::AArch64(options) => vec![options.flags()],
            QemuTarget::RiscV(options) => options.flags().collect(),
            QemuTarget::PowerPC => vec!["-mcpu=pwr8".into(), "-mcpu=pwr10".into()],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct X86CompileOptions {
    pub word_size: CpuWordSize,
    #[serde(default)]
    pub sse3: bool,
    #[serde(default)]
    pub adx: bool,
    #[serde(default)]
    pub bmi: bool,
    #[serde(default)]
    pub bmi2: bool,
    #[serde(default)]
    pub sse42: bool,
}

impl X86CompileOptions {
    pub fn flags(&self) -> impl Iterator<Item = &'static str> {
        let word = match self.word_size {
            CpuWordSize::B32 => "-m32",
            CpuWordSize::B64 => "-m64",
        };
        [word]
            .into_iter()
            .chain(self.sse3.then_some("-msse3"))
            .chain(self.adx.then_some("-madx"))
            .chain(self.bmi.then_some("-mbmi"))
            .chain(self.bmi2.then_some("-mbmi2"))
            .chain(self.sse42.then_some("-msse4.2"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct AArchCompileOptions {
    #[serde(default)]
    pub aes: bool,
    #[serde(default)]
    pub jscvt: bool,
}

impl AArchCompileOptions {
    pub fn flags(&self) -> String {
        format!(
            "-march=armv8-a{}{}",
            if self.aes { "+aes" } else { "" },
            if self.jscvt { "+jscvt" } else { "" }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct MemoryValue {
    pub base: u64,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct RegisterValue {
    pub name: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct UserOp {
    pub sleigh_name: String,
    pub function_name: String,
}
