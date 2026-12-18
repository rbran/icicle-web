mod user_ops;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

use crate::icicle_cpu::mem::{Mapping, perm};
use crate::icicle_cpu::{Environment, ExceptionCode, VmExit};
use crate::{
    DefaultClock, DefaultElfReader, DefaultJit, TestVm, build_arch, build_config, build_vm,
};
use icicle_cpu::{Arch, Cpu};
use icicle_jit::JIT;
use icicle_vm::Vm;
use icicle_vm::linux::LinuxCpu;
use test_cases::{Case, ExitExpect, MemoryValue, Program, RegisterValue, Run};

/// Runs every run of a case, building a fresh VM for each one.
pub fn run_case(case_path: &Path, case: &Case) {
    run_case_inner(case_path, case, false)
}

pub fn run_case_with_dump(case_path: &Path, case: &Case) {
    run_case_inner(case_path, case, true)
}

fn run_case_inner(case_path: &Path, case: &Case, dump: bool) {
    let mut vm = build_vm_for_test(case).unwrap();
    for (index, run) in case.runs.iter().enumerate() {
        if let Err(err) = run_single_case(&mut vm, case_path, case, run, dump) {
            panic!("case `{}` (run {index}) failed: {err}", case.name);
        }
        vm.reset();
    }
}

pub fn build_vm_for_test(case: &Case) -> Result<Vm<DefaultClock, DefaultJit>, String> {
    build_vm_for_case(case, cfg!(target_arch = "wasm32"))
}

/// Builds a VM for `case`, optionally disabling the JIT backend.
pub fn build_vm_for_case(
    case: &Case,
    enable_jit: bool,
) -> Result<Vm<DefaultClock, DefaultJit>, String> {
    /// Cache the archs, so we only need to parse it once per test
    static ARCHS: LazyLock<Mutex<HashMap<String, Arc<Mutex<Option<Arch>>>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));

    let config = build_config(&case.triple)?;
    // lock the global hashmap and insert the triple or get the empty one
    let arch_lock = Arc::clone(
        ARCHS
            .lock()
            .unwrap()
            .entry(case.triple.clone())
            .or_default(),
    );
    // lock the triple entry and compile the arch if empty, otherwise just
    // wait until the arch is build.
    let arch = {
        let mut guard = arch_lock.lock().unwrap();
        match guard.as_ref() {
            Some(arch) => arch.clone(),
            None => {
                let arch = build_arch(&config)?;
                *guard = Some(arch.clone());
                arch
            }
        }
    };
    let mut vm = build_vm(&config, arch)
        .map_err(|err| format!("failed to build VM for {}: {err}", case.triple))?;
    vm.enable_jit = enable_jit;
    Ok(vm)
}

pub fn run_single_case(
    vm: &mut Vm<DefaultClock, DefaultJit>,
    case_path: &Path,
    case: &Case,
    run: &Run,
    dump: bool,
) -> Result<VmExit, String> {
    vm.icount_limit = u64::MAX;
    vm.next_timer = u64::MAX;

    for user_op in &case.user_ops {
        let userop_idx = vm.cpu.sleigh().get_userop(&user_op.sleigh_name).unwrap();
        let userop = userop_by_name(&user_op.function_name).unwrap();
        vm.cpu.set_helper(userop_idx, userop);
    }

    load_program(vm, case_path, case)?;

    map_stack(&mut *vm)?;
    apply_setup(&mut *vm, run)?;
    if let Some(isa_mode) = case.isa_mode {
        vm.cpu.set_isa_mode(isa_mode);
    }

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
    check_exit(&mut *vm, case, run, exit)?;
    check_jit(&mut *vm, case)?;
    Ok(exit)
}

/// Loads the case's ELF image or maps its raw machine code.
pub(crate) fn load_program(vm: &mut TestVm, case_path: &Path, case: &Case) -> Result<(), String> {
    match &case.program {
        Program::Elf(_) => {
            vm.set_env(DefaultElfReader::default());
            vm.env
                .as_mut_any()
                .downcast_mut::<DefaultElfReader>()
                .ok_or_else(|| "failed to install ElfReader".to_string())?
                .load(
                    &mut vm.cpu,
                    case_path
                        .join(case.elf_file())
                        .as_os_str()
                        .as_encoded_bytes(),
                )?;
        }
        Program::Raw(MemoryValue { base, data }) => {
            vm.set_env(());
            let bytes = data_to_bytes(data);
            vm.cpu.mem.map_memory_len(
                *base,
                bytes.len() as u64,
                Mapping {
                    perm: perm::READ | perm::EXEC,
                    value: 0,
                },
            );
            vm.cpu
                .mem
                .write_bytes(*base, &bytes, perm::NONE)
                .map_err(|err| format!("failed to write raw program: {err:?}"))?;
            vm.cpu.write_pc(*base);
        }
    }
    Ok(())
}

/// Maps a small stack and points the architecture's stack pointer at it.
///
/// `generic_on_boot` does not set up a stack, so tests that use `call`/`ret` (e.g. the shared
/// `crt0.S` that calls `main`) need one.
pub(crate) fn map_stack(vm: &mut TestVm) -> Result<(), String> {
    const STACK_BASE: u64 = 0x10000;
    const STACK_SIZE: u64 = 0x10000;
    // Some ABIs (e.g. PPC64 ELFv1) write into the caller's frame at positive
    // offsets from the initial stack pointer before allocating their own frame,
    // so keep a page mapped above `sp`.
    const STACK_GUARD: u64 = 0x1000;

    if vm.cpu.arch.reg_sp.is_invalid() {
        return Ok(());
    }

    vm.cpu.mem.map_memory_len(
        STACK_BASE,
        STACK_SIZE + STACK_GUARD,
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
pub(crate) fn apply_setup(vm: &mut TestVm, setup: &Run) -> Result<(), String> {
    for MemoryValue { base, data } in &setup.start_memory {
        let bytes: Vec<u8> = data_to_bytes(data);
        let len = bytes.len() as u64;
        // Map only the requested bytes. The region may already be mapped (e.g. it overlaps the
        // code or the stack), in which case just add read/write permission instead of replacing
        // the mapping, which would drop the executable bit from the code page.
        if !vm.cpu.mem.map_memory_len(
            *base,
            len,
            Mapping {
                perm: perm::READ | perm::WRITE,
                value: 0,
            },
        ) {
            vm.cpu
                .mem
                .update_perm(*base, len, perm::READ | perm::WRITE)
                .map_err(|err| {
                    format!("failed to update setup memory perms at {base:#x}: {err:?}")
                })?;
        }
        vm.cpu
            .mem
            .write_bytes(*base, &bytes, perm::NONE)
            .map_err(|err| format!("failed to write setup memory at {base:#x}: {err:?}"))?;
    }

    for RegisterValue { name, value } in &setup.start_registers {
        let var = vm
            .cpu
            .arch
            .sleigh
            .get_varnode(&name)
            .ok_or_else(|| format!("setup register `{name}` not found"))?;
        vm.cpu.write_reg(var, *value as u64);
    }

    Ok(())
}

pub(crate) fn check_exit(
    vm: &mut TestVm,
    case: &Case,
    expect: &Run,
    exit: VmExit,
) -> Result<(), String> {
    let ok = match expect.expected_exit {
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

    for RegisterValue {
        name,
        value: expected,
    } in &expect.expected_registers
    {
        let var = vm
            .cpu
            .arch
            .sleigh
            .get_varnode(&name)
            .ok_or_else(|| format!("register `{name}` not found"))?;
        let actual = vm.cpu.read_reg(var);
        if actual != *expected as u64 {
            return Err(format!(
                "register {name}: expected {expected:#x}, got {actual:#x}"
            ));
        }
    }

    for MemoryValue { base, data } in &expect.expected_memory {
        let expected = data_to_bytes(data);
        let mut actual = vec![0u8; expected.len()];
        vm.cpu
            .mem
            .read_bytes(*base, &mut actual, perm::READ)
            .map_err(|err| format!("failed to read memory at {base:#x}: {err:?}"))?;
        if actual != expected {
            return Err(format!(
                "memory at {base:#x}: expected {expected:02x?}, got {actual:02x?}"
            ));
        }
    }
    Ok(())
}

fn check_return_address(vm: &mut TestVm, case: &Case) -> Result<(), String> {
    let Program::Elf { .. } = &case.program else {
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

#[cfg(target_family = "wasm")]
pub(crate) fn check_jit(vm: &mut TestVm, case: &Case) -> Result<(), String> {
    if !case.check_jit || !vm.enable_jit {
        return Ok(());
    }

    if vm.jit.compiled_modules() == 0 {
        return Err("no wasm modules were compiled (the code was interpreted)".into());
    }

    let entry = match &case.program {
        Program::Elf { .. } => vm.env.debug_info().map(|info| info.entry_ptr).unwrap_or(0),
        Program::Raw(mem) => mem.base,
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
pub(crate) fn check_jit(_vm: &mut TestVm, _case: &Case) -> Result<(), String> {
    Ok(())
}

fn data_to_bytes(data: &str) -> Vec<u8> {
    data.as_bytes()
        .chunks(2)
        .map(|x| {
            let [a, b] = x.try_into().unwrap();
            (hex_digit_to_byte(a) << 4) | hex_digit_to_byte(b)
        })
        .collect()
}

const fn hex_digit_to_byte(digit: u8) -> u8 {
    match digit {
        b'0'..=b'9' => 0x0 + (digit - b'0'),
        b'a'..=b'f' => 0xA + (digit - b'a'),
        b'A'..=b'F' => 0xA + (digit - b'A'),
        _ => unreachable!(),
    }
}

pub fn userop_by_name(name: &str) -> Option<fn(&mut Cpu, pcode::VarNode, [pcode::Value; 2])> {
    match name {
        "halt_exec" => Some(user_ops::halt_exec),
        "nop_user_op" => Some(user_ops::nop_user_op),
        _ => None,
    }
}
