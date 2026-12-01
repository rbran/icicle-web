//! Discovers the test corpus in `tests/cases/**/case.toml`, builds any missing `test.elf`, and
//! generates `$OUT_DIR/cases.rs`.
//!
//! The generated file contains a `CASES` table plus one test function per case. Both the wasm
//! (`tests/web.rs`) and native (`tests/native.rs`) entry points include it, so adding a case only
//! requires adding a directory with a `case.toml` and either an ELF or inline raw bytes.
//!
//! Cases with a `[build]` section are compiled from their source (`test.S` or `test.c`) if the ELF
//! does not already exist. Existing binaries are never overwritten.

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use serde::Deserialize;

#[derive(Deserialize)]
struct CaseFile {
    name: String,
    triple: String,
    #[serde(default)]
    elf: Option<String>,
    #[serde(default)]
    raw: Option<String>,
    #[serde(default)]
    base: Option<u64>,
    #[serde(default)]
    isa_mode: u8,
    #[serde(default)]
    icount_limit: Option<u64>,
    #[serde(default = "default_true")]
    check_jit: bool,
    /// How to build the ELF from source, if it is not checked in.
    #[serde(default)]
    build: Option<BuildFile>,
    /// One or more independent setup/expect runs of the same program.
    #[serde(default)]
    runs: Vec<RunFile>,
    // Legacy single-run fields, used when `runs` is empty.
    #[serde(default)]
    setup: SetupFile,
    #[serde(default)]
    expect: ExpectFile,
}

/// Build configuration for a case compiled from source.
#[derive(Deserialize, Default, Clone)]
struct BuildFile {
    /// `"asm"` for the i686 `test.S` cases, `"qemu"` for the imported QEMU `test.c` cases.
    #[serde(default)]
    kind: String,
    #[serde(default)]
    compiler: Option<String>,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    emulation: Option<String>,
    #[serde(default)]
    crt0: Option<String>,
    #[serde(default)]
    qemu_dir: Option<String>,
    #[serde(default)]
    source: Option<String>,
}

/// A single setup/expect pair for a case.
#[derive(Deserialize, Clone)]
struct RunFile {
    #[serde(default)]
    setup: SetupFile,
    #[serde(default)]
    expect: ExpectFile,
}

/// Input state applied before the program runs (registers and memory).
#[derive(Deserialize, Default, Clone)]
struct SetupFile {
    #[serde(default)]
    registers: BTreeMap<String, i64>,
    #[serde(default)]
    memory: BTreeMap<String, String>,
}

#[derive(Deserialize, Default, Clone)]
struct ExpectFile {
    #[serde(default = "default_exit")]
    exit: String,
    #[serde(default)]
    registers: BTreeMap<String, i64>,
    #[serde(default)]
    memory: BTreeMap<String, String>,
}

fn default_true() -> bool {
    true
}

fn default_exit() -> String {
    "terminated".to_string()
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let cases_dir = manifest_dir.join("tests/cases");
    println!("cargo:rerun-if-changed={}", cases_dir.display());

    let mut cases = Vec::new();
    if cases_dir.exists() {
        visit(&cases_dir, &mut cases);
    }
    cases.sort_by(|a, b| a.1.name.cmp(&b.1.name));

    // Build any missing ELFs before validating/emitting the cases.
    for (path, case) in &cases {
        if let Some(build) = &case.build {
            build_case(&manifest_dir, path, case, build);
        }
    }

    let mut names = HashSet::new();
    for (path, case) in &cases {
        if !names.insert(case.name.clone()) {
            panic!(
                "duplicate case name `{}` (at {})",
                case.name,
                path.display()
            );
        }

        match (&case.elf, &case.raw) {
            (Some(_), Some(_)) => {
                panic!("case `{}` specifies both `elf` and `raw`", case.name)
            }
            (None, None) => {
                panic!("case `{}` must specify either `elf` or `raw`", case.name)
            }
            _ => {}
        }

        if let Some(elf) = &case.elf {
            let elf = path.parent().unwrap().join(elf);
            if !elf.exists() {
                panic!(
                    "ELF `{}` for case `{}` does not exist and could not be built",
                    elf.display(),
                    case.name
                );
            }
            println!("cargo:rerun-if-changed={}", elf.display());
        }
        println!("cargo:rerun-if-changed={}", path.display());
    }

    let case_tokens = cases
        .iter()
        .map(|(path, case)| emit_case(&manifest_dir, path, case));

    // Generate one test function per case; each builds its own VM (and parses its SLEIGH spec).
    let test_tokens = cases.iter().enumerate().map(|(index, (_, case))| {
        let function = format_ident!("test_{}", sanitize(&case.name));
        quote! {
            #[cfg_attr(target_family = "wasm", wasm_bindgen_test)]
            #[cfg_attr(not(target_family = "wasm"), test)]
            fn #function() {
                ::icicle_web::test_cases::run_case(&crate::CASES[#index]);
            }
        }
    });

    let output = quote! {
        #[doc = "@generated by build.rs from tests/cases/**/case.toml"]
        pub static CASES: &[::icicle_web::test_cases::Case] = &[#(#case_tokens),*];
        #(#test_tokens)*
    };

    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("cases.rs");
    fs::write(&out_path, output.to_string()).unwrap();
}

fn visit(dir: &Path, cases: &mut Vec<(PathBuf, CaseFile)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            visit(&path, cases);
        } else if path.file_name().and_then(|name| name.to_str()) == Some("case.toml") {
            let text = fs::read_to_string(&path).unwrap();
            let case: CaseFile = toml::from_str(&text)
                .unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()));
            cases.push((path, case));
        }
    }
}

fn build_case(manifest_dir: &Path, case_path: &Path, case: &CaseFile, build: &BuildFile) {
    let Some(elf_rel) = &case.elf else {
        return;
    };
    let case_dir = case_path.parent().unwrap();
    let elf = case_dir.join(elf_rel);
    if elf.exists() {
        return;
    }

    let result = match build.kind.as_str() {
        "asm" => build_asm(manifest_dir, case_dir, build, &elf),
        "qemu" => build_qemu(manifest_dir, case_dir, build, &elf),
        "riscv-tests" => build_riscv_tests(manifest_dir, case_dir, build, &elf),
        other => panic!(
            "unknown build kind `{other}` in {}",
            case_path.display()
        ),
    };
    if let Err(err) = result {
        panic!("failed to build {}: {err}", elf.display());
    }
}

fn build_asm(
    manifest_dir: &Path,
    case_dir: &Path,
    build: &BuildFile,
    elf: &Path,
) -> Result<(), String> {
    let compiler = build.compiler.as_deref().unwrap_or("gcc");
    let source = case_dir.join(build.source.as_deref().unwrap_or("test.S"));
    let crt0 = manifest_dir.join(
        build
            .crt0
            .as_deref()
            .unwrap_or("tests/cases/common/crt0.S"),
    );

    let mut cmd = Command::new(compiler);
    cmd.args(&build.flags);
    cmd.args([
        "-nostdlib",
        "-static",
        "-Wl,-Ttext=0x08048000",
        "-Wl,--build-id=none",
        "-o",
    ]);
    cmd.arg(elf);
    cmd.arg(crt0);
    cmd.arg(source);
    run(cmd)
}

fn build_qemu(
    manifest_dir: &Path,
    case_dir: &Path,
    build: &BuildFile,
    elf: &Path,
) -> Result<(), String> {
    let compiler = build.compiler.as_deref().unwrap_or("clang");
    let source = case_dir.join(build.source.as_deref().unwrap_or("test.c"));
    let runtime = manifest_dir.join("tests/qemu");
    let qemu = manifest_dir.join("qemu-11.1.3");
    let tmp = PathBuf::from("/tmp").join(format!("icicle-qemu-{}", std::process::id()));
    fs::create_dir_all(&tmp).map_err(|e| format!("failed to create temp dir: {e}"))?;

    let result = (|| {
        let test_obj = tmp.join("test.o");
        compile_qemu(compiler, build, &source, &test_obj, &runtime, &qemu)?;

        let mut rt_objs = Vec::new();
        for f in [build.crt0.as_deref().unwrap_or(""), "abort.c", "minilib.c"] {
            if f.is_empty() {
                continue;
            }
            let o = tmp.join(format!("{f}.o"));
            compile_qemu(compiler, build, &runtime.join(f), &o, &runtime, &qemu)?;
            rt_objs.push(o);
        }

        let mut cmd = Command::new("ld.lld");
        cmd.args([
            "-m",
            build.emulation.as_deref().unwrap_or(""),
            "-z",
            "max-page-size=0x1000",
            "-z",
            "common-page-size=0x1000",
            "-T",
        ]);
        cmd.arg(runtime.join("linker.ld"));
        cmd.args(["-e", "_start", "-o"]);
        cmd.arg(elf);
        cmd.arg(&test_obj);
        cmd.args(&rt_objs);
        run(cmd)
    })();

    let _ = fs::remove_dir_all(&tmp);
    result
}

/// Build a test from the upstream `riscv-tests` corpus.
///
/// The test sources are self-contained: the importer copies the upstream `.S` into the case
/// directory and the shared `RVTEST_*` macros/linker script are vendored under
/// `tests/riscv-tests/`. The test is linked with its own `env/p/link.ld`, so the entry point is at
/// `0x8000_0000` and `RVTEST_PASS`/`RVTEST_FAIL` report through `ecall`.
fn build_riscv_tests(
    manifest_dir: &Path,
    case_dir: &Path,
    build: &BuildFile,
    elf: &Path,
) -> Result<(), String> {
    let compiler = build.compiler.as_deref().unwrap_or("clang");
    let compiler = if compiler == "clang" {
        find_clang()
    } else {
        compiler.to_string()
    };
    let source = case_dir.join(build.source.as_deref().unwrap_or("test.S"));
    let support = manifest_dir.join("tests/riscv-tests");

    let mut cmd = Command::new(&compiler);
    cmd.arg(format!(
        "--target={}",
        build.target.as_deref().unwrap_or("riscv64-unknown-elf")
    ));
    cmd.args(&build.flags);
    cmd.args([
        "-nostdlib",
        "-static",
        "-fno-pic",
        "-mno-relax",
        "-fuse-ld=lld",
        "-I",
    ]);
    cmd.arg(support.join("env/p"));
    cmd.arg("-I");
    cmd.arg(support.join("macros/scalar"));
    cmd.arg("-T");
    cmd.arg(support.join("env/p/link.ld"));
    cmd.arg("-o");
    cmd.arg(elf);
    cmd.arg(source);
    run(cmd)
}

fn compile_qemu(
    compiler: &str,
    build: &BuildFile,
    src: &Path,
    obj: &Path,
    runtime: &Path,
    qemu: &Path,
) -> Result<(), String> {
    let is_clang = compiler == "clang";
    let compiler = if is_clang { find_clang() } else { compiler.to_string() };
    let mut cmd = Command::new(&compiler);
    if is_clang {
        cmd.arg(format!(
            "--target={}",
            build.target.as_deref().unwrap_or("")
        ));
    }
    cmd.args(&build.flags);
    cmd.args([
        "-nostdlib",
        "-ffreestanding",
        "-O2",
        "-fno-pic",
        "-fno-stack-protector",
        "-fno-asynchronous-unwind-tables",
        "-fno-unwind-tables",
        "-I",
    ]);
    cmd.arg(runtime.join("include"));
    cmd.arg("-I");
    cmd.arg(qemu.join("tests/tcg/multiarch"));
    cmd.arg("-I");
    cmd.arg(qemu.join("tests/tcg").join(build.qemu_dir.as_deref().unwrap_or("")));
    cmd.arg("-I");
    cmd.arg(qemu.join("include"));
    cmd.args(["-c"]);
    cmd.arg(src);
    cmd.arg("-o");
    cmd.arg(obj);
    run(cmd)
}

/// Pick a clang whose resource dir contains the builtin headers.
///
/// The nix-wrapped clang is single-target and lacks the cross-target resource dir, so prefer an
/// unwrapped clang (e.g. `clang-unwrapped` from the dev shell).
fn find_clang() -> String {
    if let Ok(c) = env::var("CLANG") {
        if clang_has_headers(&c) {
            return c;
        }
    }
    if let Ok(entries) = fs::read_dir("/nix/store") {
        let mut candidates: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path().join("bin/clang"))
            .filter(|p| p.exists())
            // Skip nix `clang-wrapper` binaries: they inject host flags and are single-target.
            .filter(|p| !p.to_string_lossy().contains("wrapper"))
            .collect();
        candidates.sort();
        for c in candidates {
            let c = c.to_string_lossy().into_owned();
            if clang_has_headers(&c) {
                return c;
            }
        }
    }
    "clang".to_string()
}

fn clang_has_headers(clang: &str) -> bool {
    Command::new(clang)
        .arg("-print-resource-dir")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            let res = String::from_utf8_lossy(&o.stdout).trim().to_string();
            Path::new(&res).join("include/stddef.h").exists()
        })
        .unwrap_or(false)
}

fn run(mut cmd: Command) -> Result<(), String> {
    // The nix-shell TMPDIR may point at a directory that no longer exists.
    cmd.env("TMPDIR", "/tmp");
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run {cmd:?}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "command failed: {cmd:?}\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

fn emit_case(manifest_dir: &Path, path: &Path, case: &CaseFile) -> TokenStream {
    let name = case.name.as_str();
    let triple = case.triple.as_str();

    let program = if let Some(elf) = &case.elf {
        let elf = path.parent().unwrap().join(elf);
        let elf = elf.strip_prefix(manifest_dir).unwrap_or(&elf);
        let elf = elf.to_string_lossy().replace('\\', "/");
        quote! { ::icicle_web::test_cases::Program::Elf(#elf) }
    } else {
        let raw = case.raw.as_ref().unwrap();
        let bytes = parse_hex_bytes(raw)
            .unwrap_or_else(|err| panic!("invalid raw bytes `{raw}` in {}: {err}", path.display()));
        let base = case.base.unwrap_or(0x1000);
        quote! { ::icicle_web::test_cases::Program::Raw { bytes: &[#(#bytes),*], base: #base } }
    };

    let icount_limit = match case.icount_limit {
        Some(limit) => quote! { ::core::option::Option::Some(#limit) },
        None => quote! { ::core::option::Option::None },
    };

    let check_jit = case.check_jit;
    let isa_mode = case.isa_mode;

    // Fall back to the legacy top-level `[setup]`/`[expect]` when no `[[runs]]` are given.
    let runs: Vec<RunFile> = if case.runs.is_empty() {
        vec![RunFile { setup: case.setup.clone(), expect: case.expect.clone() }]
    } else {
        case.runs.clone()
    };

    let run_tokens = runs.iter().map(|run| {
        let exit = match run.expect.exit.as_str() {
            "terminated" => quote! { Terminated },
            "halt" => quote! { Halt },
            "invalid_instruction" => quote! { InvalidInstruction },
            "instruction_limit" => quote! { InstructionLimit },
            "syscall" => quote! { Syscall },
            other => panic!("unknown exit `{other}` in {}", path.display()),
        };

        let registers = run.expect.registers.iter().map(|(name, value)| {
            let value = u64::try_from(*value).unwrap_or_else(|_| {
                panic!(
                    "register `{name}` in {} must be a non-negative integer",
                    path.display()
                )
            });
            quote! { (#name, #value) }
        });

        let memory = run.expect.memory.iter().map(|(addr, bytes)| {
            let addr = parse_u64(addr).unwrap_or_else(|err| {
                panic!("invalid address `{addr}` in {}: {err}", path.display())
            });
            let bytes = parse_hex_bytes(bytes).unwrap_or_else(|err| {
                panic!("invalid bytes `{bytes}` in {}: {err}", path.display())
            });
            quote! { (#addr, &[#(#bytes),*]) }
        });

        let setup_registers = run.setup.registers.iter().map(|(name, value)| {
            let value = u64::try_from(*value).unwrap_or_else(|_| {
                panic!(
                    "setup register `{name}` in {} must be a non-negative integer",
                    path.display()
                )
            });
            quote! { (#name, #value) }
        });

        let setup_memory = run.setup.memory.iter().map(|(addr, bytes)| {
            let addr = parse_u64(addr).unwrap_or_else(|err| {
                panic!("invalid setup address `{addr}` in {}: {err}", path.display())
            });
            let bytes = parse_hex_bytes(bytes).unwrap_or_else(|err| {
                panic!("invalid setup bytes `{bytes}` in {}: {err}", path.display())
            });
            quote! { (#addr, &[#(#bytes),*]) }
        });

        quote! {
            ::icicle_web::test_cases::Run {
                setup: ::icicle_web::test_cases::Setup {
                    registers: &[#(#setup_registers),*],
                    memory: &[#(#setup_memory),*],
                },
                expect: ::icicle_web::test_cases::Expect {
                    exit: ::icicle_web::test_cases::ExitExpect::#exit,
                    registers: &[#(#registers),*],
                    memory: &[#(#memory),*],
                },
            }
        }
    });

    quote! {
        ::icicle_web::test_cases::Case {
            name: #name,
            triple: #triple,
            program: #program,
            isa_mode: #isa_mode,
            icount_limit: #icount_limit,
            check_jit: #check_jit,
            runs: &[#(#run_tokens),*],
        }
    }
}

fn parse_u64(value: &str) -> Result<u64, String> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16).map_err(|err| err.to_string())
    } else {
        value.parse::<u64>().map_err(|err| err.to_string())
    }
}

fn parse_hex_bytes(value: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    for part in value.split_whitespace() {
        let part = part.strip_prefix("0x").unwrap_or(part);
        if part.len() % 2 != 0 {
            return Err(format!("odd-length hex byte `{part}`"));
        }
        for index in (0..part.len()).step_by(2) {
            bytes.push(
                u8::from_str_radix(&part[index..index + 2], 16).map_err(|err| err.to_string())?,
            );
        }
    }
    Ok(bytes)
}

fn sanitize(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        out.insert(0, '_');
    }
    out
}
