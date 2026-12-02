//! Shared harness for the emulator test corpus.
//!
//! `build.rs` discovers cases in `tests/cases/**/case.toml` and emits `$OUT_DIR/cases.rs`.
//! Both `tests/web.rs` (wasm) and `tests/native.rs` include that file and call [`run_case`].

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use crate::icicle_cpu::mem::{Mapping, perm};
use crate::icicle_cpu::{Environment, ExceptionCode, VmExit};
use crate::{DefaultElfReader, JsDate, TestVm, WasmJit, build_arch, build_config, build_vm};
use icicle_cpu::Arch;
use icicle_jit::JIT;
use icicle_vm::Vm;

include!(concat!(env!("OUT_DIR"), "/cases.rs"));

/// A single test case, generated from `case.toml`.
pub struct Case {
    pub name: &'static str,
    pub triple: &'static str,
    pub program: Program,
    /// ISA mode (e.g. ARM vs. Thumb). 0 for architectures without modes.
    pub isa_mode: u8,
    /// Optional instruction limit. Useful for programs that loop forever.
    pub icount_limit: Option<u64>,
    /// Whether to require that the JIT compiled the entry point (wasm only).
    pub check_jit: bool,
    /// One or more independent setup/expect runs of the same program.
    pub runs: &'static [Run],
}

/// A single setup/expect pair for a case.
pub struct Run {
    pub setup: Setup,
    pub expect: Expect,
}

/// Input state applied before the program runs.
pub struct Setup {
    pub registers: &'static [(&'static str, u64)],
    pub memory: &'static [(u64, &'static [u8])],
}

/// The guest program for a case.
pub enum Program {
    /// An ELF file, relative to the crate root.
    Elf(&'static str),
    /// Raw machine code mapped at `base`.
    Raw { bytes: &'static [u8], base: u64 },
}

/// Declarative expectations for a case.
pub struct Expect {
    pub exit: ExitExpect,
    pub registers: &'static [(&'static str, u64)],
    pub memory: &'static [(u64, &'static [u8])],
}

/// The expected VM exit.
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

/// Runs every run of a case, building a fresh VM for each one.
pub fn run_case(case: &Case) {
    run_case_inner(case, false)
}

pub fn run_case_with_dump(case: &Case) {
    run_case_inner(case, true)
}

fn run_case_inner(case: &Case, dump: bool) {
    for (index, run) in case.runs.iter().enumerate() {
        if let Err(err) = run_single_case(case, run, dump) {
            panic!("case `{}` (run {index}) failed: {err}", case.name);
        }
    }
}

pub fn run_single_case(case: &Case, run: &Run, dump: bool) -> Result<(Vm<JsDate, WasmJit>, VmExit), String> {
    /// Cache the archs, so we only need to parse it once per test
    static ARCHS: LazyLock<Mutex<HashMap<&'static str, Arc<Mutex<Option<Arch>>>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));

    let config = build_config(case.triple)?;
    // lock the global hashmap and insert the triple or get the empty one
    let arch_lock = Arc::clone(ARCHS.lock().unwrap().entry(case.triple).or_default());
    // lock the triple entry and compile the arch if empty, otherwise just
    // wait until the arch is build.
    let arch = arch_lock
        .lock()
        .unwrap()
        .get_or_insert_with(|| build_arch(&config).unwrap())
        .clone();
    let mut vm = build_vm(&config, arch)
        .map_err(|err| format!("failed to build VM for {}: {err}", case.triple))?;
    vm.icount_limit = u64::MAX;
    vm.next_timer = u64::MAX;

    match case.program {
        Program::Elf(path) => {
            vm.set_env(DefaultElfReader::default());
            vm.env
                .as_mut_any()
                .downcast_mut::<DefaultElfReader>()
                .ok_or_else(|| "failed to install ElfReader".to_string())?
                .load(&mut vm.cpu, elf_path(path).as_bytes())?;
        }
        Program::Raw { bytes, base } => {
            vm.set_env(());
            vm.cpu.mem.map_memory_len(
                base,
                bytes.len() as u64,
                Mapping {
                    perm: perm::READ | perm::EXEC,
                    value: 0,
                },
            );
            vm.cpu
                .mem
                .write_bytes(base, bytes, perm::NONE)
                .map_err(|err| format!("failed to write raw program: {err:?}"))?;
            vm.cpu.write_pc(base);
        }
    }

    map_stack(&mut vm)?;
    apply_setup(&mut vm, &run.setup)?;
    vm.cpu.set_isa_mode(case.isa_mode);

    if let Some(limit) = case.icount_limit {
        vm.icount_limit = limit;
    }

    if dump {
        vm.jit.set_il_dump(Some(String::new()));
    }
    let exit = vm.run();
    if dump {
        let dump = vm.jit.il_dump().unwrap();
        crate::log(&format!(
            "---------------DUMP START---------------\n{dump}\n--------------- DUMP END ---------------\n"
        ));
        vm.jit.il_dump();
    }
    check_exit(&mut vm, case, &run.expect, exit)?;
    check_registers(&mut vm, &run.expect)?;
    check_memory(&mut vm, &run.expect)?;
    check_jit(&mut vm, case)?;
    Ok((vm, exit))
}

/// Maps a small stack and points the architecture's stack pointer at it.
///
/// `generic_on_boot` does not set up a stack, so tests that use `call`/`ret` (e.g. the shared
/// `crt0.S` that calls `main`) need one.
fn map_stack(vm: &mut TestVm) -> Result<(), String> {
    const STACK_BASE: u64 = 0x10000;
    const STACK_SIZE: u64 = 0x10000;

    if vm.cpu.arch.reg_sp.is_invalid() {
        return Ok(());
    }

    vm.cpu.mem.map_memory_len(
        STACK_BASE,
        STACK_SIZE,
        Mapping {
            perm: perm::READ | perm::WRITE,
            value: 0,
        },
    );
    vm.cpu
        .write_reg(vm.cpu.arch.reg_sp, STACK_BASE + STACK_SIZE);
    Ok(())
}

/// Applies the case's `[setup]` memory and register inputs.
///
/// Memory regions are (re)mapped read/write so that the test can rely on the exact bytes it
/// requested, and registers are written after the stack is set up so an explicit `sp` wins.
fn apply_setup(vm: &mut TestVm, setup: &Setup) -> Result<(), String> {
    for &(addr, bytes) in setup.memory {
        let len = bytes.len() as u64;
        // Map only the requested bytes. The region may already be mapped (e.g. it overlaps the
        // code or the stack), in which case just add read/write permission instead of replacing
        // the mapping, which would drop the executable bit from the code page.
        if !vm.cpu.mem.map_memory_len(
            addr,
            len,
            Mapping {
                perm: perm::READ | perm::WRITE,
                value: 0,
            },
        ) {
            vm.cpu
                .mem
                .update_perm(addr, len, perm::READ | perm::WRITE)
                .map_err(|err| {
                    format!("failed to update setup memory perms at {addr:#x}: {err:?}")
                })?;
        }
        vm.cpu
            .mem
            .write_bytes(addr, bytes, perm::NONE)
            .map_err(|err| format!("failed to write setup memory at {addr:#x}: {err:?}"))?;
    }

    for &(name, value) in setup.registers {
        let var = vm
            .cpu
            .arch
            .sleigh
            .get_varnode(name)
            .ok_or_else(|| format!("setup register `{name}` not found"))?;
        vm.cpu.write_reg(var, value);
    }

    Ok(())
}

fn check_exit(vm: &mut TestVm, case: &Case, expect: &Expect, exit: VmExit) -> Result<(), String> {
    let ok = match expect.exit {
        ExitExpect::Terminated => matches!(
            exit,
            VmExit::Halt | VmExit::UnhandledException((ExceptionCode::InvalidInstruction, _))
        ),
        ExitExpect::Halt => exit == VmExit::Halt,
        ExitExpect::InvalidInstruction => matches!(
            exit,
            VmExit::UnhandledException((ExceptionCode::InvalidInstruction, _))
        ),
        ExitExpect::InstructionLimit => exit == VmExit::InstructionLimit,
        ExitExpect::Syscall => matches!(
            exit,
            VmExit::UnhandledException((ExceptionCode::Syscall, _))
        ),
    };

    if !ok {
        let pc = vm.cpu.read_pc();
        return Err(format!("unexpected exit with pc {pc:#08X}: {exit:?}"));
    }

    // `crt0.S` places `test_done` immediately before its `ud2`. If the program terminated there,
    // the VM should have stopped at that address.
    if matches!(
        exit,
        VmExit::Halt | VmExit::UnhandledException((ExceptionCode::InvalidInstruction, _))
    ) {
        check_return_address(vm, case)?;
    }

    Ok(())
}

fn check_return_address(vm: &mut TestVm, case: &Case) -> Result<(), String> {
    let Program::Elf(_) = case.program else {
        return Ok(());
    };

    let Some(expected) = vm.env.lookup_symbol("test_done") else {
        return Ok(());
    };

    let actual = vm.cpu.read_pc();
    if actual != expected {
        return Err(format!(
            "VM stopped at {actual:#x}, expected {expected:#x} (`test_done`)"
        ));
    }

    Ok(())
}

fn check_registers(vm: &mut TestVm, expect: &Expect) -> Result<(), String> {
    for &(name, expected) in expect.registers {
        let var = vm
            .cpu
            .arch
            .sleigh
            .get_varnode(name)
            .ok_or_else(|| format!("register `{name}` not found"))?;
        let actual = vm.cpu.read_reg(var);
        if actual != expected {
            return Err(format!(
                "register {name}: expected {expected:#x}, got {actual:#x}"
            ));
        }
    }
    Ok(())
}

fn check_memory(vm: &mut TestVm, expect: &Expect) -> Result<(), String> {
    for &(addr, expected) in expect.memory {
        let mut actual = vec![0u8; expected.len()];
        vm.cpu
            .mem
            .read_bytes(addr, &mut actual, perm::READ)
            .map_err(|err| format!("failed to read memory at {addr:#x}: {err:?}"))?;
        if actual != expected {
            return Err(format!(
                "memory at {addr:#x}: expected {expected:02x?}, got {actual:02x?}"
            ));
        }
    }
    Ok(())
}

#[cfg(target_family = "wasm")]
fn check_jit(vm: &mut TestVm, case: &Case) -> Result<(), String> {
    if !case.check_jit || !vm.enable_jit {
        return Ok(());
    }

    if vm.jit.compiled_modules() == 0 {
        return Err("no wasm modules were compiled (the code was interpreted)".into());
    }

    let entry = match case.program {
        Program::Elf(_) => vm.env.debug_info().map(|info| info.entry_ptr).unwrap_or(0),
        Program::Raw { base, .. } => base,
    };
    if entry != 0 && !vm.jit.compiled_entry_points().contains(&entry) {
        return Err(format!(
            "the entry point {entry:#x} was not compiled: {:x?}",
            vm.jit.compiled_entry_points()
        ));
    }

    Ok(())
}

#[cfg(not(target_family = "wasm"))]
fn check_jit(_vm: &mut TestVm, _case: &Case) -> Result<(), String> {
    Ok(())
}

#[cfg(target_family = "wasm")]
fn elf_path(path: &str) -> String {
    path.to_string()
}

#[cfg(not(target_family = "wasm"))]
fn elf_path(path: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(path)
        .to_string_lossy()
        .into_owned()
}
