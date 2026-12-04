//! Discovers the test corpus in `tests/cases/**/case.toml`, builds any missing `test.elf`, and
//! generates `$OUT_DIR/cases.rs`.
//!
//! The generated file contains a `CASES` table plus one test function per case. Both the wasm
//! (`tests/web.rs`) and native (`tests/native.rs`) entry points include it, so adding a case only
//! requires adding a directory with a `case.toml` and either an ELF or inline raw bytes.
//!
//! Cases with a `[build]` section are compiled from their source (`test.S` or `test.c`) if the ELF
//! does not already exist. Existing binaries are never overwritten.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use test_cases::BuildKind;
use test_cases::Case;
use test_cases::Program;
use test_cases::QemuCompileOptions;
use test_cases::RiscVCompileOptions;

use quote::{format_ident, quote};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let cases_dir = manifest_dir.join("tests/cases");
    println!("cargo:rerun-if-changed={}", cases_dir.display());

    let mut cases = Vec::new();
    visit(&cases_dir, &mut cases);

    // Build any missing ELFs before validating/emitting the cases.
    for (path, case) in &cases {
        build_case(&manifest_dir, path, case);
    }

    // Generate one test function per case; each builds its own VM (and parses its SLEIGH spec).
    let test_tokens = cases.iter().map(|(case_path, case)| {
        let function = format_ident!("test_{}", sanitize(&case.name));
        let case_path = case_path.strip_prefix(&manifest_dir).unwrap().to_string_lossy();
        quote! {
            #[cfg_attr(target_family = "wasm", wasm_bindgen_test)]
            #[cfg_attr(not(target_family = "wasm"), test)]
            fn #function() {
                run_case(std::path::Path::new(#case_path));
            }
        }
    });

    let output = quote! {
        #(#test_tokens)*
    };
    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("run_tests.rs");
    fs::write(&out_path, output.to_string()).unwrap();
}

fn visit(dir: &Path, cases: &mut Vec<(PathBuf, Case)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            visit(&path, cases);
        } else if path.file_name().and_then(|name| name.to_str()) == Some("case.yaml") {
            let text = fs::read_to_string(&path).unwrap();
            let case: Case = serde_yaml::from_str(&text)
                .unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()));
            cases.push((path, case));
        }
    }
}

fn build_case(manifest_dir: &Path, case_path: &Path, case: &Case) {
    match &case.program {
        Program::Elf {
            build: BuildKind::I686(file),
        } => build_i686(manifest_dir, case_path, case, &file),
        Program::Elf {
            build: BuildKind::Qemu(options),
        } => build_qemu(manifest_dir, case_path, case, options),
        Program::Elf {
            build: BuildKind::RiscVTests(options),
        } => build_riscv_tests(manifest_dir, case_path, options),
        // Nothing to build
        Program::Raw(_) => return,
    }
}

fn build_i686(manifest_dir: &Path, case_path: &Path, _case: &Case, _file: &str) {
    let elf = case_path.parent().unwrap().join("test.elf");
    if elf.exists() {
        return;
    }

    let source = case_path.parent().unwrap().join("test.S");
    let crt0 = manifest_dir.join("tests/cases/common/crt0.S");

    let mut cmd = Command::new("gcc");
    cmd.args([
        "-m32",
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

fn build_qemu(manifest_dir: &Path, case_path: &Path, _case: &Case, options: &QemuCompileOptions) {
    let elf = case_path.parent().unwrap().join("test.elf");
    if elf.exists() {
        return;
    }

    let tmpdir = tempfile::tempdir().unwrap();
    let tmp = tmpdir.path();

    let source = case_path.parent().unwrap().join("test.c");
    let runtime = manifest_dir.join("tests/qemu");

    let test_obj = tmp.join("test.o");
    compile_qemu(manifest_dir, &source, &test_obj, &runtime, options);

    let mut rt_objs = Vec::new();
    for f in [options.crt0()].into_iter().chain(["abort.c", "minilib.c"]) {
        if f.is_empty() {
            continue;
        }
        let o = tmp.join(format!("{f}.o"));
        compile_qemu(manifest_dir, &runtime.join(f), &o, &runtime, options);
        rt_objs.push(o);
    }

    let mut cmd = Command::new("ld.lld");
    cmd.args([
        "-m",
        options.out_file(),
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
}

fn build_riscv_tests(manifest_dir: &Path, case_path: &Path, options: &RiscVCompileOptions) {
    let elf = case_path.parent().unwrap().join("test.elf");
    if elf.exists() {
        return;
    }

    let compiler = find_clang();
    let source = case_path.parent().unwrap().join("test.S");

    let mut cmd = Command::new(&compiler);
    cmd.arg(format!("--target={}", options.target()));
    cmd.args(options.flags());
    cmd.args([
        "-nostdlib",
        "-static",
        "-fno-pic",
        "-mno-relax",
        "-fuse-ld=lld",
        "-I",
    ]);
    cmd.arg(manifest_dir.join("tests/riscv-tests/env/p"));
    cmd.arg("-I");
    cmd.arg(manifest_dir.join("tests/riscv-tests/macros/scalar/"));
    cmd.arg("-T");
    cmd.arg(manifest_dir.join("tests/riscv-tests/env/p/link.ld"));
    cmd.arg("-o");
    cmd.arg(elf);
    cmd.arg(source);
    run(cmd)
}

fn compile_qemu(
    manifest_dir: &Path,
    src: &Path,
    obj: &Path,
    runtime: &Path,
    options: &QemuCompileOptions,
) {
    let compiler = match options.compiler {
        test_cases::Compiler::Gcc => "gcc".into(),
        test_cases::Compiler::Clang => find_clang(),
    };
    let mut cmd = Command::new(&compiler);
    if options.compiler != test_cases::Compiler::Gcc
        || !matches!(options.target, test_cases::QemuTarget::X86(_))
    {
        cmd.arg(format!("--target={}", options.target()));
    }

    cmd.args(options.flags());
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
    cmd.arg(runtime);
    cmd.arg("-I");
    // TODO migrate this dir
    cmd.arg(manifest_dir.join("qemu-11.1.3/tests/tcg/multiarch"));
    cmd.arg("-c");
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

fn run(mut cmd: Command) {
    let output = cmd
        .output()
        .unwrap_or_else(|e| panic!("failed to run {cmd:?}: {e}"));
    if !output.status.success() {
        panic!(
            "command failed: {cmd:?}\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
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
