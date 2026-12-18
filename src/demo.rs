//! Browser demo API.
//!
//! Exposes a small catalog of multi-architecture test programs and a runner that returns
//! structured results (registers, disassembly, JIT statistics, and the generated WebAssembly
//! text) for the main page.

use std::path::Path;

use icicle_jit::JIT;
use icicle_vm::debug::dump_disasm;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::test_cases as harness;
use crate::TestVm;
use test_cases::{Case, Run};

const MAX_DISASM_CHARS: usize = 24_000;
const MAX_WAT_CHARS: usize = 40_000;

struct ProgramDef {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    source: &'static str,
    cases: &'static [CaseDef],
}

struct CaseDef {
    arch: &'static str,
    label: &'static str,
    path: &'static str,
    note: &'static str,
}

macro_rules! multiarch_cases {
    ($program:literal) => {
        &[
            CaseDef {
                arch: "x86_64",
                label: "x86-64",
                path: concat!("tests/cases/multiarch/", $program, "/x86_64/case.yaml"),
                note: "",
            },
            CaseDef {
                arch: "i386",
                label: "i386",
                path: concat!("tests/cases/multiarch/", $program, "/i386/case.yaml"),
                note: "",
            },
            CaseDef {
                arch: "arm",
                label: "ARM",
                path: concat!("tests/cases/multiarch/", $program, "/arm/case.yaml"),
                note: "",
            },
            CaseDef {
                arch: "aarch64",
                label: "AArch64",
                path: concat!("tests/cases/multiarch/", $program, "/aarch64/case.yaml"),
                note: "",
            },
            CaseDef {
                arch: "riscv64",
                label: "RISC-V 64",
                path: concat!("tests/cases/multiarch/", $program, "/riscv64/case.yaml"),
                note: "",
            },
            CaseDef {
                arch: "ppc64",
                label: "PPC64",
                path: concat!("tests/cases/multiarch/", $program, "/ppc64/case.yaml"),
                note: "Known gap: PPC64 ELFv1 descriptors / incomplete PPC64 support",
            },
        ]
    };
}

const PROGRAMS: &[ProgramDef] = &[
    ProgramDef {
        id: "integer",
        title: "Integer & memory",
        description: "8/16/32/64-bit arithmetic, bit operations, division, structs, recursion, and function pointers.",
        source: "tests/cases/multiarch/integer/test.c",
        cases: multiarch_cases!("integer"),
    },
    ProgramDef {
        id: "switch",
        title: "Switch & indirect calls",
        description: "Dense, signed, and sparse switch dispatch, jump tables, and function pointer tables.",
        source: "tests/cases/multiarch/switch/test.c",
        cases: multiarch_cases!("switch"),
    },
    ProgramDef {
        id: "shift",
        title: "Shifts",
        description: "Left/right shifts, logical and arithmetic right shifts, and variable counts at 8/16/32/64-bit boundaries.",
        source: "tests/cases/multiarch/shift/test.c",
        cases: multiarch_cases!("shift"),
    },
    ProgramDef {
        id: "overflow",
        title: "Overflow & carry",
        description: "Signed/unsigned add/sub/mul overflow detection, multi-word carry/borrow propagation, and flag edge cases.",
        source: "tests/cases/multiarch/overflow/test.c",
        cases: multiarch_cases!("overflow"),
    },
];

#[derive(Serialize)]
struct Catalog {
    programs: Vec<CatalogProgram>,
}

#[derive(Serialize)]
struct CatalogProgram {
    id: String,
    title: String,
    description: String,
    source: String,
    cases: Vec<CatalogCase>,
}

#[derive(Serialize)]
struct CatalogCase {
    arch: String,
    label: String,
    triple: String,
    path: String,
    name: String,
    disabled: bool,
    note: String,
    expected: Vec<ExpectedRegister>,
}

#[derive(Serialize)]
struct ExpectedRegister {
    name: String,
    value: String,
}

#[derive(Serialize)]
struct DemoResult {
    ok: bool,
    case: String,
    triple: String,
    arch: String,
    backend: String,
    exit: String,
    pc: String,
    icount: u64,
    setup_ms: f64,
    run_ms: f64,
    total_ms: f64,
    jit: JitStats,
    checks: Vec<RegisterCheck>,
    registers: Vec<RegisterValue>,
    disasm: String,
    disasm_truncated: bool,
    wat: String,
    wat_truncated: bool,
    wat_modules: usize,
    error: Option<String>,
}

#[derive(Serialize, Default)]
struct JitStats {
    enabled: bool,
    compiled_modules: usize,
    compiled_entry_points: usize,
    hits: u64,
    misses: u64,
}

#[derive(Serialize)]
struct RegisterCheck {
    name: String,
    expected: String,
    actual: String,
    ok: bool,
}

#[derive(Serialize)]
struct RegisterValue {
    name: String,
    value: String,
}

/// Returns the demo catalog as JSON.
#[wasm_bindgen]
pub fn demo_catalog() -> String {
    let catalog = build_catalog();
    serde_json::to_string(&catalog)
        .unwrap_or_else(|err| format!("{{\"error\":\"failed to serialize catalog: {err}\"}}"))
}

/// Runs one case and returns a JSON result with registers, disassembly, JIT stats, and WAT.
#[wasm_bindgen]
pub fn run_demo_case(case_path: &str, enable_jit: bool, capture_wat: bool) -> String {
    let result = run_demo_case_inner(case_path, enable_jit, capture_wat);
    serde_json::to_string(&result).unwrap_or_else(|err| {
        format!("{{\"ok\":false,\"error\":\"failed to serialize result: {err}\"}}")
    })
}

fn build_catalog() -> Catalog {
    let programs = PROGRAMS
        .iter()
        .map(|def| {
            let cases = def
                .cases
                .iter()
                .map(|case_def| {
                    let path = Path::new(case_def.path);
                    let (name, triple, disabled, expected) = match read_file(path)
                        .ok()
                        .and_then(|data| serde_yaml::from_slice::<Case>(&data).ok())
                    {
                        Some(case) => {
                            let expected = case
                                .runs
                                .first()
                                .map(|run| {
                                    run.expected_registers
                                        .iter()
                                        .map(|reg| ExpectedRegister {
                                            name: reg.name.clone(),
                                            value: format!("{:#x}", reg.value as u64),
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            (case.name, case.triple, case.disabled, expected)
                        }
                        None => (case_def.arch.to_string(), String::new(), false, Vec::new()),
                    };
                    CatalogCase {
                        arch: case_def.arch.to_string(),
                        label: case_def.label.to_string(),
                        triple,
                        path: case_def.path.to_string(),
                        name,
                        disabled,
                        note: case_def.note.to_string(),
                        expected,
                    }
                })
                .collect();
            CatalogProgram {
                id: def.id.to_string(),
                title: def.title.to_string(),
                description: def.description.to_string(),
                source: def.source.to_string(),
                cases,
            }
        })
        .collect();
    Catalog { programs }
}

fn run_demo_case_inner(case_path: &str, enable_jit: bool, capture_wat: bool) -> DemoResult {
    let total_start = now_ms();
    let path = Path::new(case_path);
    let data = match read_file(path) {
        Ok(data) => data,
        Err(err) => return error_result(case_path, enable_jit, err),
    };
    let case: Case = match serde_yaml::from_slice(&data) {
        Ok(case) => case,
        Err(err) => {
            return error_result(
                case_path,
                enable_jit,
                format!("failed to parse {case_path}: {err}"),
            );
        }
    };
    let Some(run) = case.runs.first() else {
        return error_result(
            case_path,
            enable_jit,
            format!("case {case_path} has no runs"),
        );
    };
    let case_dir = path.parent().unwrap_or_else(|| Path::new("."));

    let setup_start = now_ms();
    let mut vm = match harness::build_vm_for_case(&case, enable_jit) {
        Ok(vm) => vm,
        Err(err) => return error_result(case_path, enable_jit, err),
    };
    if let Err(err) = setup_vm(&mut vm, case_dir, &case, run) {
        return error_result(case_path, enable_jit, err);
    }
    if capture_wat {
        vm.jit.set_il_dump(Some(String::new()));
    }
    let setup_ms = now_ms() - setup_start;

    let run_start = now_ms();
    let exit = vm.run();
    let run_ms = now_ms() - run_start;

    let check_result = harness::check_exit(&mut vm, &case, run, exit)
        .and_then(|_| harness::check_jit(&mut vm, &case));
    let total_ms = now_ms() - total_start;

    let pc = vm.cpu.read_pc();
    let icount = vm.cpu.icount();
    let registers = gather_registers(&mut vm, &case.triple);
    let checks = gather_checks(&mut vm, run);
    let disasm_raw = dump_disasm(&vm).unwrap_or_default();
    let (disasm, disasm_truncated) = truncate_chars(&disasm_raw, MAX_DISASM_CHARS);
    let wat_modules = wat_dumps(&vm);
    let wat_raw = wat_modules.first().cloned().unwrap_or_default();
    let (wat, wat_truncated) = truncate_chars(&wat_raw, MAX_WAT_CHARS);
    let jit = jit_stats(&vm);

    DemoResult {
        ok: check_result.is_ok(),
        case: case.name,
        triple: case.triple.clone(),
        arch: arch_label(&case.triple),
        backend: backend_name(enable_jit).to_string(),
        exit: format!("{exit:?}"),
        pc: format!("{pc:#x}"),
        icount,
        setup_ms,
        run_ms,
        total_ms,
        jit,
        checks,
        registers,
        disasm,
        disasm_truncated,
        wat,
        wat_truncated,
        wat_modules: wat_modules.len(),
        error: check_result.err(),
    }
}

fn setup_vm(vm: &mut TestVm, case_dir: &Path, case: &Case, run: &Run) -> Result<(), String> {
    vm.icount_limit = u64::MAX;
    vm.next_timer = u64::MAX;

    for user_op in &case.user_ops {
        let userop_idx = vm
            .cpu
            .arch
            .sleigh
            .get_userop(&user_op.sleigh_name)
            .ok_or_else(|| format!("userop `{}` not found", user_op.sleigh_name))?;
        let userop = harness::userop_by_name(&user_op.function_name)
            .ok_or_else(|| format!("unknown userop function `{}`", user_op.function_name))?;
        vm.cpu.set_helper(userop_idx, userop);
    }

    harness::load_program(vm, case_dir, case)?;
    harness::map_stack(vm)?;
    harness::apply_setup(vm, run)?;
    if let Some(isa_mode) = case.isa_mode {
        vm.cpu.set_isa_mode(isa_mode);
    }
    if let Some(limit) = case.icount_limit {
        vm.icount_limit = limit;
    }
    Ok(())
}

fn gather_registers(vm: &mut TestVm, triple: &str) -> Vec<RegisterValue> {
    let mut registers = Vec::new();
    let mut has_pc = false;
    for name in register_names(triple) {
        if let Some(var) = vm.cpu.arch.sleigh.get_varnode(name) {
            if var == vm.cpu.arch.reg_pc {
                has_pc = true;
            }
            let value = vm.cpu.read_reg(var);
            registers.push(RegisterValue {
                name: (*name).to_string(),
                value: format!("{value:#x}"),
            });
        }
    }
    if !has_pc {
        let value = vm.cpu.read_pc();
        registers.push(RegisterValue {
            name: "pc".to_string(),
            value: format!("{value:#x}"),
        });
    }
    registers
}

fn gather_checks(vm: &mut TestVm, run: &Run) -> Vec<RegisterCheck> {
    run.expected_registers
        .iter()
        .map(|expected| {
            let actual = vm
                .cpu
                .arch
                .sleigh
                .get_varnode(&expected.name)
                .map(|var| vm.cpu.read_reg(var));
            let expected_value = expected.value as u64;
            let ok = actual.is_some_and(|value| value == expected_value);
            RegisterCheck {
                name: expected.name.clone(),
                expected: format!("{expected_value:#x}"),
                actual: actual
                    .map(|value| format!("{value:#x}"))
                    .unwrap_or_else(|| "?".to_string()),
                ok,
            }
        })
        .collect()
}

fn register_names(triple: &str) -> &'static [&'static str] {
    let arch = triple.split('-').next().unwrap_or("");
    match arch {
        "x86_64" => &[
            "RAX", "RBX", "RCX", "RDX", "RSI", "RDI", "RBP", "RSP", "R8", "R9", "R10", "R11",
            "R12", "R13", "R14", "R15", "RIP", "ZF", "CF", "SF", "OF",
        ],
        "i686" | "i386" => &[
            "EAX", "EBX", "ECX", "EDX", "ESI", "EDI", "EBP", "ESP", "EIP", "ZF", "CF", "SF", "OF",
        ],
        "arm" => &[
            "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "sp",
            "lr", "pc", "cpsr", "CY", "ZR", "NG", "OV",
        ],
        "aarch64" => &[
            "x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7", "x8", "x9", "x10", "x11", "x12", "x13",
            "x14", "x15", "x16", "x17", "x18", "x19", "x20", "x21", "x22", "x23", "x24", "x25",
            "x26", "x27", "x28", "x29", "x30", "sp", "pc", "NG", "ZR", "CY", "OV",
        ],
        "riscv64" | "riscv32" => &[
            "ra", "sp", "gp", "tp", "t0", "t1", "t2", "s0", "s1", "a0", "a1", "a2", "a3", "a4",
            "a5", "a6", "a7", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "t3",
            "t4", "t5", "t6", "pc",
        ],
        "powerpc64" | "powerpc" => &[
            "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "r13",
            "r14", "r15", "r16", "r17", "r18", "r19", "r20", "r21", "r22", "r23", "r24", "r25",
            "r26", "r27", "r28", "r29", "r30", "r31", "pc",
        ],
        _ => &[],
    }
}

fn arch_label(triple: &str) -> String {
    let arch = triple.split('-').next().unwrap_or(triple);
    match arch {
        "x86_64" => "x86-64",
        "i686" | "i386" => "i386",
        "arm" => "ARM",
        "aarch64" => "AArch64",
        "riscv64" => "RISC-V 64",
        "riscv32" => "RISC-V 32",
        "powerpc64" => "PPC64",
        other => other,
    }
    .to_string()
}

fn backend_name(enable_jit: bool) -> &'static str {
    if enable_jit {
        "jit"
    } else {
        "interp"
    }
}

fn error_result(case_path: &str, enable_jit: bool, message: String) -> DemoResult {
    DemoResult {
        ok: false,
        case: case_path.to_string(),
        triple: String::new(),
        arch: String::new(),
        backend: backend_name(enable_jit).to_string(),
        exit: String::new(),
        pc: String::new(),
        icount: 0,
        setup_ms: 0.0,
        run_ms: 0.0,
        total_ms: 0.0,
        jit: JitStats {
            enabled: enable_jit,
            ..Default::default()
        },
        checks: Vec::new(),
        registers: Vec::new(),
        disasm: String::new(),
        disasm_truncated: false,
        wat: String::new(),
        wat_truncated: false,
        wat_modules: 0,
        error: Some(message),
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> (String, bool) {
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => {
            let mut out = String::with_capacity(idx + 16);
            out.push_str(&text[..idx]);
            out.push_str("\n… (truncated)");
            (out, true)
        }
        None => (text.to_string(), false),
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    #[cfg(target_arch = "wasm32")]
    {
        crate::get_file(path).map_err(|err| format!("failed to read {}: {err}", path.display()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))
    }
}

#[cfg(target_arch = "wasm32")]
fn jit_stats(vm: &TestVm) -> JitStats {
    JitStats {
        enabled: vm.enable_jit,
        compiled_modules: vm.jit.compiled_modules(),
        compiled_entry_points: vm.jit.compiled_entry_points().len(),
        hits: vm.jit.jit_hits(),
        misses: vm.jit.jit_misses(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn jit_stats(vm: &TestVm) -> JitStats {
    JitStats {
        enabled: vm.enable_jit,
        ..Default::default()
    }
}

#[cfg(target_arch = "wasm32")]
fn wat_dumps(vm: &TestVm) -> Vec<String> {
    vm.jit.wat_dumps().to_vec()
}

#[cfg(not(target_arch = "wasm32"))]
fn wat_dumps(_vm: &TestVm) -> Vec<String> {
    Vec::new()
}

#[cfg(target_arch = "wasm32")]
fn now_ms() -> f64 {
    use wasm_bindgen::JsCast;
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("performance"))
        .ok()
        .and_then(|perf| js_sys::Reflect::get(&perf, &JsValue::from_str("now")).ok())
        .and_then(|now| now.dyn_into::<js_sys::Function>().ok())
        .and_then(|now| now.call0(&JsValue::UNDEFINED).ok())
        .and_then(|value| value.as_f64())
        .unwrap_or_else(js_sys::Date::now)
}

#[cfg(not(target_arch = "wasm32"))]
fn now_ms() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}
