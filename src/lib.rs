use std::path::Path;

pub use icicle_cpu;
use icicle_cpu::Arch;
use icicle_cpu::debug_info::DebugInfo;
use icicle_cpu::elf::ElfLoader;
use icicle_cpu::mem::{Mapping, perm};
use icicle_cpu::{Config, Cpu, Environment, ExceptionCode, VmExit};
use sleigh_compile::InputReader;

use wasm_bindgen::prelude::*;

pub mod wasm_backend;
pub use wasm_backend::WasmJit;

/// The JIT backend used by [`build_vm`].

#[cfg(target_arch = "wasm32")]
pub type DefaultJit = WasmJit;
#[cfg(not(target_arch = "wasm32"))]
pub type DefaultJit = icicle_jit::dummy_backend::JIT;

/// The clock used by [`build_vm`].

#[cfg(target_arch = "wasm32")]
pub type DefaultClock = JsDate;
#[cfg(not(target_arch = "wasm32"))]
pub type DefaultClock = icicle_vm::time::StdClock;

/// The VM type returned by [`build_vm`].
pub type TestVm = icicle_vm::Vm<DefaultClock, DefaultJit>;

/// An [`Environment`] that loads ELF images through an [`ElfLoader`].
///
/// On wasm the loader fetches files with a synchronous `XmlHttpRequest`; natively it reads them
/// from the filesystem. This lets the same test harness run in both environments.
pub struct ElfReader<L = DefaultElfLoader> {
    loader: L,
    debug_info: DebugInfo,
}

impl<L: Default> Default for ElfReader<L> {
    fn default() -> Self {
        Self {
            loader: L::default(),
            debug_info: DebugInfo::default(),
        }
    }
}

impl<L: ElfLoader + 'static> Environment for ElfReader<L> {
    fn load(&mut self, cpu: &mut Cpu, path: &[u8]) -> Result<(), String> {
        let metadata = self.loader.load_elf(cpu, path)?;
        if metadata.interpreter.is_some() {
            return Err("dynamically linked binaries are not supported".into());
        }

        self.debug_info = metadata.debug_info;
        self.debug_info.entry_ptr = metadata.binary.entry_ptr;
        (cpu.arch.on_boot)(cpu, metadata.binary.entry_ptr);
        Ok(())
    }

    fn handle_exception(&mut self, _: &mut Cpu) -> Option<VmExit> {
        None
    }

    fn debug_info(&self) -> Option<&DebugInfo> {
        Some(&self.debug_info)
    }

    fn snapshot(&mut self) -> Box<dyn std::any::Any> {
        Box::new(())
    }

    fn restore(&mut self, _: &Box<dyn std::any::Any>) {}
}

/// The default ELF loader for the current target.
#[cfg(target_family = "wasm")]
pub type DefaultElfLoader = HttpGetFile;

/// The default ELF loader for the current target.
#[cfg(not(target_family = "wasm"))]
pub type DefaultElfLoader = FsElfLoader;

/// Reads ELF files from the local filesystem.
#[cfg(not(target_family = "wasm"))]
#[derive(Clone, Copy, Default)]
pub struct FsElfLoader;

#[cfg(not(target_arch = "wasm32"))]
impl ElfLoader for FsElfLoader {}

/// The default [`ElfReader`] for the current target.
pub type DefaultElfReader = ElfReader<DefaultElfLoader>;

#[derive(Clone, Copy, Default)]
pub struct HttpGetFile;
impl InputReader for HttpGetFile {
    type Reader = std::io::Cursor<Vec<u8>>;

    fn exists(&mut self, _path: &Path) -> bool {
        // TODO use a request to verify if the file exists?
        true
    }

    fn buf_reader(&mut self, path: &Path) -> std::io::Result<Self::Reader> {
        get_file(path).map(std::io::Cursor::new)
    }
}

impl ElfLoader for HttpGetFile {
    const DYNAMIC_MEMORY: bool = true;

    fn read_file(&mut self, path: &[u8]) -> Result<Vec<u8>, String> {
        get_file(Path::new(str::from_utf8(path).unwrap()))
            .map_err(|e| format!("Unable to get file: {e}"))
    }
}

fn get_file(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::{Error, ErrorKind};

    let url = path
        .to_str()
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "path is not valid UTF-8"))?;

    let xhr = web_sys::XmlHttpRequest::new()
        .map_err(|e| Error::other(format!("failed to create XmlHttpRequest: {e:?}")))?;

    // `false` = synchronous request.
    xhr.open_with_async("GET", url, false)
        .map_err(|e| Error::other(format!("failed to open {url}: {e:?}")))?;

    xhr.set_response_type(web_sys::XmlHttpRequestResponseType::Arraybuffer);

    xhr.send()
        .map_err(|e| Error::other(format!("failed to GET {url}: {e:?}")))?;

    let status = xhr
        .status()
        .map_err(|e| Error::other(format!("failed to read status for {url}: {e:?}")))?;
    if status != 200 {
        return Err(Error::new(
            ErrorKind::NotFound,
            format!("GET {url} returned HTTP {status}"),
        ));
    }

    let response = xhr
        .response()
        .map_err(|e| Error::other(format!("failed to read body of {url}: {e:?}")))?;

    Ok(js_sys::Uint8Array::new(&response).to_vec())
}

// The performance.now() have a good resolution and is monotonic.
// Js Date.now() is less desirable because it could jump forwards in time
// due to clock ajustments, like summer-time
#[derive(Clone)]
pub struct JsDate(Option<web_sys::Performance>);
impl icicle_vm::time::HostClock for JsDate {
    type HostTime = JsInstant;

    fn now(&self) -> Self::HostTime {
        if let Some(per) = &self.0 {
            JsInstant(per.now())
        } else {
            JsInstant(js_sys::Date::now())
        }
    }
}

#[derive(Clone, Copy)]
pub struct JsInstant(f64);
impl icicle_vm::time::HostTime for JsInstant {
    fn duration_since(&self, earlier: Self) -> std::time::Duration {
        // `performance.now()` is monotonic, so this is non-negative in practice. Clamp anyway:
        // `Duration::from_secs_f64` panics on negative or NaN input.
        let millis = (self.0 - earlier.0).max(0.0);
        std::time::Duration::from_secs_f64(millis / 1000.0)
    }
}

pub fn build_config(triple: &str) -> Result<Config, String> {
    Ok(Config {
        triple: triple
            .parse()
            .map_err(|_| format!("unknown target triple: {triple}"))?,
        enable_jit: cfg!(target_arch = "wasm32"),
        enable_shadow_stack: false,
        ..Config::default()
    })
}

#[cfg(target_arch = "wasm32")]
pub fn build_arch(config: &Config) -> Result<Arch, String> {
    icicle_vm::build_arch(config, Path::new("/ghidra/Ghidra/Processors"), HttpGetFile)
        .map_err(|err| format!("failed to build vm: {err}"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn build_arch(config: &Config) -> Result<Arch, String> {
    icicle_vm::build_arch(
        config,
        Path::new("ghidra/Ghidra/Processors"),
        sleigh_compile::FileReader,
    )
    .map_err(|err| format!("failed to build vm: {err}"))
}

#[cfg(target_arch = "wasm32")]
pub fn build_vm(
    config: &Config,
    arch: Arch,
) -> Result<icicle_vm::Vm<DefaultClock, DefaultJit>, String> {
    let performance_time =
        js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("performance"))
            .ok()
            .and_then(|value| value.dyn_into::<web_sys::Performance>().ok());
    icicle_vm::build_vm::<JsDate, WasmJit>(&config, arch, JsDate(performance_time))
        .map_err(|err| format!("failed to build vm: {err}"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn build_vm(
    config: &Config,
    arch: Arch,
) -> Result<icicle_vm::Vm<DefaultClock, DefaultJit>, String> {
    icicle_vm::build_vm::<_, icicle_jit::DefaultJIT>(&config, arch, icicle_vm::time::StdClock)
        .map_err(|err| format!("failed to build vm: {err}"))
}

/// Builds a VM for `triple`.
///
/// On wasm this uses the [`WasmJit`] backend, which compiles guest blocks into WebAssembly
/// modules at runtime. Natively (e.g. `cargo test`) the JIT is disabled and everything runs on
/// the interpreter.
pub fn build_default_vm(triple: &str) -> Result<icicle_vm::Vm<DefaultClock, DefaultJit>, String> {
    let config = build_config(triple)?;
    let arch = build_arch(&config)?;
    build_vm(&config, arch)
}

/// Runs `mov eax, 0x2a; inc eax; ud2` and returns the final value of `eax`.
///
/// `ud2` is used as the terminator because it raises `InvalidInstruction`, which stops the VM.
/// (`hlt` cannot be used: the x86 SLEIGH spec lifts it to `goto inst_start`, i.e. an infinite
/// self-loop, unless the halt patcher is registered.)
#[allow(dead_code)] // Only used by the wasm entry point and by tests.
fn execute_test_program() -> Result<u32, String> {
    let mut vm = build_default_vm("i686-none")?;

    vm.cpu.mem.map_memory_len(
        0x1000,
        0x100,
        Mapping {
            perm: perm::READ | perm::EXEC,
            value: 0,
        },
    );

    static CODE: &[u8] = &[
        0xB8, 0x2A, 0x00, 0x00, 0x00, // mov eax, 0x2a
        0x40, // inc eax
        0x0F, 0x0B, // ud2
    ];
    vm.cpu
        .mem
        .write_bytes(0x1000, CODE, perm::NONE)
        .map_err(|err| format!("failed to write code: {err:?}"))?;

    let reg_eax = vm
        .cpu
        .arch
        .sleigh
        .get_varnode("EAX")
        .ok_or_else(|| "EAX register not found".to_string())?;

    vm.cpu.write_pc(0x1000);
    let exit = vm.run();
    let eax = vm.cpu.read_reg(reg_eax);

    if exit != VmExit::UnhandledException((ExceptionCode::InvalidInstruction, 0)) {
        return Err(format!("unexpected VM exit: {exit:?}"));
    }
    if eax != 0x2b {
        return Err(format!("unexpected EAX value: {eax:#x}"));
    }

    Ok(eax as u32)
}

#[wasm_bindgen]
extern "C" {
    fn alert(s: &str);
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    pub fn log(s: &str);
}

/// On non-wasm targets (i.e. when running `cargo test`) there is no console, so print instead.
#[cfg(not(target_arch = "wasm32"))]
pub fn log(s: &str) {
    println!("{s}");
}

#[allow(unused_macros)] // Only used by the wasm entry points.
macro_rules! console_log {
    ($($t:tt)*) => (log(&format_args!($($t)*).to_string()))
}

#[wasm_bindgen(start)]
pub fn init() {
    #[cfg(feature = "console_error_panic_hook")]
    console_error_panic_hook::set_once();
    console_log!("init");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn greet() -> Result<(), JsValue> {
    console_log!("Hello, World");
    let mut vm = build_default_vm("aarch64-none").map_err(|e| JsValue::from_str(&e))?;
    console_log!("Hello, icicle-web! {:?}", &vm.cpu.arch.triple);

    // Enable the JIT dump and run a small program so that there is something to dump.
    run_snippet(&mut vm).map_err(|e| JsValue::from_str(&e))?;

    console_log!(
        "wasm JIT: modules={}, entry_points={:x?}",
        vm.jit.compiled_modules(),
        vm.jit.compiled_entry_points(),
    );
    console_log!("Generated wasm blocks:\n{}", vm.jit.dump());
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn run_snippet(vm: &mut icicle_vm::Vm<DefaultClock, DefaultJit>) -> Result<(), String> {
    vm.set_env(());
    vm.jit.enable_dump();
    let base = 0x8000000;
    let bytes = [0xff, 0xfb, 0x7f, 0xd9];
    vm.cpu.mem.map_memory_len(
        base,
        bytes.len().try_into().unwrap(),
        Mapping {
            perm: perm::READ | perm::EXEC,
            value: 0,
        },
    );
    vm.cpu
        .mem
        .write_bytes(base, &bytes, perm::NONE)
        .map_err(|err| format!("failed to write raw program: {err:?}"))?;
    vm.cpu.write_pc(base);

    // create stack
    const STACK_BASE: u64 = 0x10000;
    const STACK_SIZE: u64 = 0x10000;
    assert!(!vm.cpu.arch.reg_sp.is_invalid());
    vm.cpu.mem.map_memory_len(
        STACK_BASE,
        STACK_SIZE,
        Mapping {
            perm: perm::READ | perm::WRITE,
            value: 0,
        },
    );
    vm.cpu
        .write_reg(vm.cpu.arch.reg_sp, 0);

    // VM don't work with this memory addr
    const MEM_BASE: u64 = 0xfffffffffffffff0;
    const MEM_BEFORE: [u8; 16] = [0xaa; 16];
    const MEM_AFTER: [u8; 16] = [0x00; 16];
    // TODO: For some reason this function don't return, memory is getting currupted?
    let map_memory_succ = vm.cpu.mem.map_memory_len(
        MEM_BASE,
        MEM_BEFORE.len().try_into().unwrap(),
        Mapping {
            perm: perm::READ | perm::WRITE,
            value: 0,
        },
    );
    if !map_memory_succ {
        vm.cpu
            .mem
            .update_perm(
                MEM_BASE,
                MEM_BEFORE.len().try_into().unwrap(),
                perm::READ | perm::WRITE,
            )
            .map_err(|err| {
                format!("failed to update setup memory perms at {MEM_BASE:#x}: {err:?}")
            })?;
    }
    vm.cpu
        .mem
        .write_bytes(MEM_BASE, &MEM_BEFORE, perm::NONE)
        .map_err(|err| format!("failed to write setup memory at {MEM_BASE:#x}: {err:?}"))?;

    vm.icount_limit = 1;
    let _exit = vm.run();

    console_log!("VM exit: {_exit:?}");
    //assert_eq!(_exit, VmExit::Halt, "unexpected VM exit");
    let mut actual = MEM_AFTER;
    // clean the content with invalid result
    actual.iter_mut().for_each(|byte| *byte ^= 0xAA);
    vm.cpu
        .mem
        .read_bytes(MEM_BASE, &mut actual, perm::READ)
        .map_err(|err| format!("failed to read memory at {MEM_BASE:#x}: {err:?}"))?;
    if actual != MEM_AFTER {
        return Err(format!(
            "memory at {MEM_BASE:#x}: expected {MEM_AFTER:02x?}, got {actual:02x?}"
        ));
    }

    assert!(
        vm.jit.compiled_modules() > 0,
        "no wasm modules were compiled (the code was interpreted)"
    );
    Ok(())
}

/// Runs `mov eax, 0x2a; inc eax; hlt` on the interpreter and returns the value of `eax`.
///
/// This exercises the same execution path used on wasm: the VM is built without any JIT backend,
/// so every instruction is interpreted. A result of `0x2b` means the emulator works end-to-end.

#[wasm_bindgen]
pub fn run_test_program() -> Result<u32, JsValue> {
    console_log!("initializing vm...");
    let result = execute_test_program().map_err(|e| JsValue::from_str(&e));
    match &result {
        Ok(eax) => console_log!("done, EAX = {eax:#x}"),
        Err(err) => console_log!("error: {err:?}"),
    }
    result
}

#[cfg(test)]
mod tests {
    /// Runs the same program as the wasm entry point, but natively, so that the embedded-spec /
    /// interpreter path can be checked without a browser.
    #[test]
    fn embedded_specs_execute_on_interpreter() {
        let eax = super::execute_test_program().expect("test program should run to completion");
        assert_eq!(eax, 0x2b);
    }

    /// Building a VM for a `*-linux` triple exercises the more complex cspec/calling-convention
    /// path (the same one `greet` uses).
    #[test]
    fn embedded_specs_build_linux_vm() {
        let vm = super::build_default_vm("i386-unknown-linux-gnu").expect("vm should build");
        // Natively the wasm JIT is not available, so the interpreter is used.
        assert!(
            !vm.enable_jit,
            "the JIT must be disabled on non-wasm targets"
        );
    }
}
