use std::collections::HashMap;
use std::str;
use std::sync::Arc;

use icicle_cpu::{Cpu, ExceptionCode, InternalError, mem::perm};
use icicle_jit::CompilationTarget;
use icicle_jit::custom_backend::{DefaultFastLookupTable, JitCode};
use js_sys::WebAssembly::Instance;
use pcode::PcodeDisplay;
use strum::IntoEnumIterator;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_encoder::ValType;

mod wasm_function;
mod wasm_module;

// Function locals.
const PARAM_CPU: u32 = 0;
const PARAM_ADDR: u32 = 1;

const LOCAL_TMP_I32: u32 = 0;
const LOCAL_TMP_I64: u32 = 1;

const MEMORY_HOST: u32 = 0;

const ENV_NAME: &str = "env";
const ENV_MEMORY_NAME: &str = "memory";
const BLOCKS_RUN_FUNCTION: &str = "run";

// TODO remove this Error type with a enum
/// Error returned when a module cannot be generated or instantiated.
#[derive(Debug)]
pub struct WasmJitError(String);

impl std::fmt::Display for WasmJitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WasmJitError {}

fn describe(value: &JsValue) -> String {
    value.as_string().unwrap_or_else(|| format!("{value:?}"))
}

#[derive(Clone)]
pub struct WasmFunction {
    handle: js_sys::Function,
}

impl WasmFunction {
    pub fn new(handle: js_sys::Function) -> Self {
        Self { handle }
    }
}

impl JitCode for WasmFunction {
    unsafe fn execute(&mut self, cpu: *mut Cpu, addr: u64) -> u64 {
        let result = self.handle.call2(
            &JsValue::NULL,
            &JsValue::from(cpu as usize as u64),
            &JsValue::from(addr),
        );
        match result {
            Ok(value) => {
                if let Ok(next_addr) = value.dyn_into::<js_sys::BigInt>() {
                    let next_addr: u64 = next_addr.try_into().unwrap();
                    unsafe { (*cpu).write_pc(next_addr) };
                    next_addr
                } else {
                    unsafe { (*cpu).exception.code = ExceptionCode::JitError as u32 };
                    unsafe { (*cpu).exception.value = addr };
                    addr
                }
            }
            // TODO identify cause of error
            Err(_err) => {
                unsafe { (*cpu).exception.code = ExceptionCode::JitError as u32 };
                unsafe { (*cpu).exception.value = addr };
                addr
            }
        }
    }
}

/// A [`JIT`](icicle_jit::JIT) backend that compiles guest blocks into WebAssembly modules.
pub struct WasmJit {
    /// `{ env: { ... } }` import object, shared by all modules.
    imports: js_sys::Object,
    //fast_lookup: Box<[(u64, JitFunction); FAST_LOOKUP_TABLE_SIZE]>,
    jit_hit: u64,
    jit_miss: u64,
    dead: usize,
    il_dump: Option<String>,
    /// Number of wasm modules successfully compiled and instantiated.
    compiled_modules: usize,
    reg_pc: pcode::VarNode,
    entry_points: HashMap<u64, Arc<JitBlockInstance>>,
    block_mapping: HashMap<usize, Arc<JitBlockInstance>>,
    fast_lookup_table: DefaultFastLookupTable<<Self as icicle_jit::JIT>::Code>,

    address_not_translated: js_sys::Function,
    switch_to_interpreter: js_sys::Function,
    jit_compilation_error: js_sys::Function,
}

pub struct JitBlockInstance {
    _wasm: Instance,
    run: js_sys::Function,
    entry_points: Vec<u64>,
    block_ids: Vec<usize>,
}

impl WasmJit {
    /// Number of wasm modules successfully compiled and instantiated.
    pub fn compiled_modules(&self) -> usize {
        self.compiled_modules
    }

    /// Guest addresses that currently have a compiled wasm function.
    pub fn compiled_entry_points(&self) -> Vec<u64> {
        let mut entries: Vec<u64> = self.entry_points.keys().copied().collect();
        entries.sort_unstable();
        entries
    }

    /// Number of fast-lookup hits (a compiled block was re-entered).
    pub fn jit_hits(&self) -> u64 {
        self.jit_hit
    }

    /// Number of fast-lookup misses (a block had to be compiled or looked up).
    pub fn jit_misses(&self) -> u64 {
        self.jit_miss
    }

    /// Enables the debug dump of compiled modules.
    pub fn enable_dump(&mut self) {
        self.il_dump = Some(String::new());
    }

    /// Returns the debug dump of compiled modules (empty if dumping is disabled).
    pub fn dump(&self) -> &str {
        self.il_dump.as_deref().unwrap_or("")
    }
}

impl icicle_jit::JIT for WasmJit {
    type Error = WasmJitError;
    type Code = WasmFunction;

    fn new(cpu: &Cpu) -> Self {
        let address_not_translated = Closure::<dyn Fn(i64, i64) -> i64>::new(|cpu, addr| {
            let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
            cpu.exception.code = ExceptionCode::CodeNotTranslated as u32;
            cpu.exception.value = addr as u64;
            addr
        })
        .into_js_value()
        .dyn_into()
        .unwrap();
        let switch_to_interpreter = Closure::<dyn Fn(i64, i64) -> i64>::new(|cpu, addr| {
            let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
            cpu.exception.code = ExceptionCode::InternalError as u32;
            cpu.exception.value = InternalError::SwitchToInterpreter as u64;
            addr
        })
        .into_js_value()
        .dyn_into()
        .unwrap();
        let jit_compilation_error = Closure::<dyn Fn(i64, i64) -> i64>::new(|cpu, addr| {
            let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
            cpu.exception.code = ExceptionCode::InternalError as u32;
            cpu.exception.value = InternalError::SwitchToInterpreter as u64;
            addr
        })
        .into_js_value()
        .dyn_into()
        .unwrap();
        // Record the layout information the generated code needs to access the `Cpu` directly.
        Self {
            entry_points: HashMap::new(),
            block_mapping: HashMap::new(),
            jit_hit: 0,
            jit_miss: 0,
            dead: 0,
            il_dump: None,
            compiled_modules: 0,
            reg_pc: cpu.arch.reg_pc,
            imports: imports_object().expect("Unable to instanciate WasmJit"),
            address_not_translated,
            switch_to_interpreter,
            jit_compilation_error,
            fast_lookup_table: DefaultFastLookupTable::new_with(
                gen_default_fast_lookup_table_entry,
            ),
        }
    }

    fn clear(&mut self) {
        //self.fast_lookup.fill((INVALID_JUMP_TARGET, bad_lookup));
        self.entry_points.clear();
        self.block_mapping.clear();
        self.dead = 0;
        self.compiled_modules = 0;
        //self.instructions.clear();
        self.entry_points.clear();
        self.block_mapping.clear();
    }

    unsafe fn reset(&mut self) {
        self.clear();
    }

    fn should_purge(&self) -> bool {
        self.dead > self.entry_points.len() / 2 || self.dead > 0x1000
    }

    fn invalidate(&mut self, block_id: usize) {
        let Some(instance) = self.block_mapping.remove(&block_id) else {
            return;
        };

        for entry_point in &instance.entry_points {
            self.entry_points.remove(entry_point);
        }

        for idx in &instance.block_ids {
            self.block_mapping.remove(idx);
            self.dead += 1;
        }
    }

    #[inline(always)]
    fn lookup_fast(&self, addr: u64) -> Option<Self::Code> {
        self.fast_lookup_table.lookup_fast(addr)
    }

    fn add_fast_lookup(&mut self, addr: u64, entry: Self::Code) {
        self.fast_lookup_table.add_fast_lookup(addr, entry)
    }

    fn remove_fast_lookup(&mut self, addr: u64) {
        self.fast_lookup_table
            .set_entry(addr, gen_default_fast_lookup_table_entry())
    }

    fn clear_fast_lookup(&mut self) {
        self.fast_lookup_table
            .clear_with(gen_default_fast_lookup_table_entry);
    }

    fn compile(&mut self, target: &CompilationTarget) -> Result<(), Self::Error> {
        let (_, jit_instance) = compile(self, target, false).unwrap();
        let jit_instance = Arc::new(jit_instance);

        for idx in target.targets {
            self.block_mapping.insert(*idx, Arc::clone(&jit_instance));
        }

        for addr in target.entry_points() {
            self.entry_points.insert(addr, Arc::clone(&jit_instance));
        }

        self.compiled_modules += 1;
        Ok(())
    }

    fn compile_debug(
        &mut self,
        target: &CompilationTarget,
    ) -> Result<(Self::Code, u32, String, String), Self::Error> {
        let (bytes, jit_instance) = compile(self, target, false)?;
        let mut dump = String::new();
        wasmprinter::Config::new()
            .print_offsets(true)
            .print(&bytes, &mut wasmprinter::PrintFmtWrite(&mut dump))
            .map_err(|e| WasmJitError(format!("unable to generate WAT from module: {e:?}")))?;
        Ok((
            WasmFunction::new(jit_instance.run.clone()),
            bytes.len().try_into().unwrap(),
            dump,
            "".into(),
        ))
    }

    fn dump_jit_mapping(
        &self,
        _path: &std::path::Path,
        _debug_info: &icicle_cpu::debug_info::DebugInfo,
    ) -> std::io::Result<()> {
        // TODO
        Ok(())
    }

    #[inline(always)]
    fn add_jit_hit(&mut self, num: u64) {
        self.jit_hit += num;
    }

    #[inline(always)]
    fn add_jit_miss(&mut self, num: u64) {
        self.jit_miss += num;
    }

    #[inline(always)]
    fn get_entry_point(&self, addr: u64) -> Option<Self::Code> {
        self.entry_points.get(&addr).map(|instance| WasmFunction {
            handle: instance.run.clone(),
        })
    }

    #[inline(always)]
    fn dead(&self) -> usize {
        self.dead
    }

    #[inline(always)]
    fn il_dump(&mut self) -> Option<&str> {
        self.il_dump.as_deref()
    }

    #[inline(always)]
    fn set_il_dump(&mut self, value: Option<String>) {
        self.il_dump = value;
    }

    fn address_not_translated(&self) -> Self::Code {
        WasmFunction {
            handle: self.address_not_translated.clone(),
        }
    }

    fn switch_to_interpreter(&self) -> Self::Code {
        WasmFunction {
            handle: self.switch_to_interpreter.clone(),
        }
    }

    fn jit_compilation_error(&self) -> Self::Code {
        WasmFunction {
            handle: self.jit_compilation_error.clone(),
        }
    }
}

#[derive(strum::EnumIter)]
#[repr(u32)]
enum WasmEnvFunction {
    PushShadowStack,
    PopShadowStack,
    ExitInvalid,
    LogCpu,
    Interpret,
    Load8,
    Load16,
    Load32,
    Load64,
    Load128,
    Store8,
    Store16,
    Store32,
    Store64,
    Store128,
}

struct WasmEnvFunctionInfo {
    name: &'static str,
    parameters: &'static [ValType],
    return_value: Option<ValType>,
    creator: fn() -> JsValue,
}

impl WasmEnvFunction {
    pub fn info(&self) -> WasmEnvFunctionInfo {
        match self {
            WasmEnvFunction::PushShadowStack => WasmEnvFunctionInfo {
                name: "shadow_stack_push",
                parameters: &[ValType::I64, ValType::I64],
                return_value: None,
                creator: push_shadow_stack_js_func,
            },

            WasmEnvFunction::PopShadowStack => WasmEnvFunctionInfo {
                name: "shadow_stack_pop",
                parameters: &[ValType::I64, ValType::I64],
                return_value: None,
                creator: pop_shadow_stack_js_func,
            },
            WasmEnvFunction::ExitInvalid => WasmEnvFunctionInfo {
                name: "exit_invalid",
                parameters: &[ValType::I64, ValType::I64, ValType::I32],
                return_value: Some(ValType::I64),
                creator: exit_invalid_js_func,
            },
            WasmEnvFunction::LogCpu => WasmEnvFunctionInfo {
                name: "log_cpu",
                parameters: &[ValType::I64, ValType::I64, ValType::I32],
                return_value: None,
                creator: log_cpu,
            },
            WasmEnvFunction::Interpret => WasmEnvFunctionInfo {
                name: "interpret",
                parameters: &[
                    ValType::I64,
                    ValType::I64,
                    ValType::I64,
                    ValType::I64,
                    ValType::I64,
                ],
                return_value: None,
                creator: interpret_js_func,
            },
            WasmEnvFunction::Load8 => WasmEnvFunctionInfo {
                name: "load8",
                parameters: &[ValType::I64, ValType::I64],
                return_value: Some(ValType::I32),
                creator: load8_js_func,
            },
            WasmEnvFunction::Load16 => WasmEnvFunctionInfo {
                name: "load16",
                parameters: &[ValType::I64, ValType::I64],
                return_value: Some(ValType::I32),
                creator: load16_js_func,
            },
            WasmEnvFunction::Load32 => WasmEnvFunctionInfo {
                name: "load32",
                parameters: &[ValType::I64, ValType::I64],
                return_value: Some(ValType::I32),
                creator: load32_js_func,
            },
            WasmEnvFunction::Load64 => WasmEnvFunctionInfo {
                name: "load64",
                parameters: &[ValType::I64, ValType::I64],
                return_value: Some(ValType::I64),
                creator: load64_js_func,
            },
            WasmEnvFunction::Load128 => WasmEnvFunctionInfo {
                name: "load128",
                parameters: &[ValType::I64, ValType::I64],
                return_value: Some(ValType::V128),
                creator: load128_js_func,
            },
            WasmEnvFunction::Store8 => WasmEnvFunctionInfo {
                name: "store8",
                parameters: &[ValType::I64, ValType::I64, ValType::I32],
                return_value: None,
                creator: store8_js_func,
            },
            WasmEnvFunction::Store16 => WasmEnvFunctionInfo {
                name: "store16",
                parameters: &[ValType::I64, ValType::I64, ValType::I32],
                return_value: None,
                creator: store16_js_func,
            },
            WasmEnvFunction::Store32 => WasmEnvFunctionInfo {
                name: "store32",
                parameters: &[ValType::I64, ValType::I64, ValType::I32],
                return_value: None,
                creator: store32_js_func,
            },
            WasmEnvFunction::Store64 => WasmEnvFunctionInfo {
                name: "store64",
                parameters: &[ValType::I64, ValType::I64, ValType::I64],
                return_value: None,
                creator: store64_js_func,
            },
            WasmEnvFunction::Store128 => WasmEnvFunctionInfo {
                name: "store128",
                parameters: &[ValType::I64, ValType::I64, ValType::V128],
                return_value: None,
                creator: store128_js_func,
            },
        }
    }
}

fn push_shadow_stack_js_func() -> JsValue {
    Closure::<dyn Fn(i64, i64)>::new(|cpu, addr| {
        let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
        if cpu.enable_shadow_stack {
            cpu.push_shadow_stack(addr as u64);
        }
    })
    .into_js_value()
}

fn pop_shadow_stack_js_func() -> JsValue {
    Closure::<dyn Fn(i64, i64)>::new(|cpu, addr| {
        let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
        if cpu.enable_shadow_stack {
            cpu.pop_shadow_stack(addr as u64);
        }
    })
    .into_js_value()
}

fn exit_invalid_js_func() -> JsValue {
    Closure::<dyn Fn(i64, i64, i32) -> i64>::new(|cpu, addr, code| {
        let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
        cpu.exception.value = addr as u64;
        cpu.exception.code = code as u32;
        addr
    })
    .into_js_value()
}

fn log_cpu() -> JsValue {
    Closure::<dyn Fn(i64, i64, i32)>::new(|cpu, addr, id| {
        let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
        crate::log(&format!(
            "{id} addr: {addr:#08X}: cpu fuel {}->{}, icount, {}",
            cpu.fuel.start, cpu.fuel.remaining, cpu.icount
        ));
    })
    .into_js_value()
}

/// Executes a single pcode instruction in the interpreter.
///
/// The instruction is passed as four `u64` words (see `icicle_jit::runtime::pack_instruction`).
fn interpret_js_func() -> JsValue {
    Closure::<dyn Fn(i64, i64, i64, i64, i64)>::new(|cpu, a, b, c, d| {
        let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
        let inst =
            icicle_jit::runtime::unpack_instruction([a as u64, b as u64, c as u64, d as u64]);
        unsafe { cpu.interpret_unchecked(inst) };
    })
    .into_js_value()
}

/// Reads a value from guest memory through the MMU, recording a load exception on failure.
macro_rules! load_js_func {
    ($name:ident, $n:literal, $ty:ty, $ret:ty) => {
        fn $name() -> JsValue {
            Closure::<dyn Fn(i64, i64) -> $ret>::new(|cpu, addr| {
                let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
                match cpu.mem.read::<$n>(addr as u64, perm::READ | perm::INIT) {
                    Ok(v) => <$ty>::from_le_bytes(v) as $ret,
                    Err(e) => {
                        cpu.exception.code = ExceptionCode::from_load_error(e) as u32;
                        cpu.exception.value = addr as u64;
                        0
                    }
                }
            })
            .into_js_value()
        }
    };
}

/// Writes a value to guest memory through the MMU, recording a store exception on failure.
macro_rules! store_js_func {
    ($name:ident, $n:literal, $ty:ty, $arg:ty) => {
        fn $name() -> JsValue {
            Closure::<dyn Fn(i64, i64, $arg)>::new(|cpu, addr, value| {
                let cpu = unsafe { &mut *(cpu as usize as *mut Cpu) };
                let bytes = (value as $ty).to_le_bytes();
                if let Err(e) = cpu.mem.write::<$n>(addr as u64, bytes, perm::WRITE) {
                    cpu.exception.code = ExceptionCode::from_store_error(e) as u32;
                    cpu.exception.value = addr as u64;
                }
            })
            .into_js_value()
        }
    };
}

load_js_func!(load8_js_func, 1, u8, i32);
load_js_func!(load16_js_func, 2, u16, i32);
load_js_func!(load32_js_func, 4, u32, i32);
load_js_func!(load64_js_func, 8, u64, i64);
load_js_func!(load128_js_func, 16, u128, i128);

store_js_func!(store8_js_func, 1, u8, i32);
store_js_func!(store16_js_func, 2, u16, i32);
store_js_func!(store32_js_func, 4, u32, i32);
store_js_func!(store64_js_func, 8, u64, i64);
store_js_func!(store128_js_func, 16, u128, i128);

fn set_js_object(obj: &js_sys::Object, name: &str, value: JsValue) -> Result<bool, WasmJitError> {
    js_sys::Reflect::set(obj.as_ref(), &JsValue::from_str(name), &value)
        .map_err(|_e| WasmJitError("Unable to set JS Object: {name}".into()))
}

fn compile(
    jit: &mut WasmJit,
    target: &CompilationTarget,
    debug: bool,
) -> Result<(Vec<u8>, JitBlockInstance), WasmJitError> {
    if let Some(dump) = jit.il_dump.as_mut() {
        use std::fmt::Write;
        write!(dump, "---------------Compile Call---------------\n").unwrap();
        for (id, block) in target.iter() {
            write!(
                dump,
                "---------------Block {id} {:#08X} Start---------------\n",
                block.start
            )
            .unwrap();
            if let Some(entry) = &block.entry {
                write!(dump, "; entry = {entry:#08x}\n").unwrap();
            }
            for instr in &block.pcode.instructions {
                write!(dump, "{}\n", PcodeDisplay::display(instr, &())).unwrap();
            }
            write!(dump, "exit: {:?}\n", &block.exit).unwrap();
            write!(
                dump,
                "--------------- Block {id} {:#08X} End ---------------\n",
                block.start
            )
            .unwrap();
        }
        write!(dump, "---------------Compile Ret ---------------\n").unwrap();
    }
    let bytes = wasm_module::build_module(jit, target, debug)?;
    if let Some(dump) = jit.il_dump.as_mut() {
        wasmprinter::Config::new()
            .print_offsets(true)
            .print(&bytes, &mut wasmprinter::PrintFmtWrite(dump))
            .map_err(|e| WasmJitError(format!("unable to generate WAT from module: {e:?}")))?;
    }
    let instance = instantiate(&bytes, &jit.imports, target)?;
    let run_func = entry_function_from_instance(&instance)?;
    let jit_instance = JitBlockInstance {
        _wasm: instance,
        run: run_func,
        entry_points: target.entry_points().collect(),
        block_ids: target.targets.iter().copied().collect(),
    };

    Ok((bytes, jit_instance))
}

fn imports_object() -> Result<js_sys::Object, WasmJitError> {
    let env = js_sys::Object::new();
    // set the functions
    for func in WasmEnvFunction::iter() {
        let info = func.info();
        set_js_object(&env, info.name, (info.creator)())?;
    }
    // the host's linear memory.
    set_js_object(&env, ENV_MEMORY_NAME, wasm_bindgen::memory())?;

    let imports = js_sys::Object::new();
    set_js_object(&imports, ENV_NAME, JsValue::from(env))?;
    Ok(imports)
}

/// Compiles and instantiates `bytes`, returning the exported function for each entry point.
fn instantiate(
    bytes: &[u8],
    imports: &js_sys::Object,
    target: &CompilationTarget,
) -> Result<Instance, WasmJitError> {
    let buffer = js_sys::Uint8Array::from(bytes);
    let module = js_sys::WebAssembly::Module::new(buffer.as_ref()).map_err(|err| {
        let blocks = target
            .iter()
            .map(|(id, b)| (id, b.start))
            .collect::<Vec<_>>();
        WasmJitError(format!(
            "failed to compile wasm module {blocks:x?}: {}",
            describe(&err)
        ))
    })?;

    let instance = js_sys::WebAssembly::Instance::new(&module, imports).map_err(|err| {
        let blocks = target
            .iter()
            .map(|(id, b)| (id, b.start))
            .collect::<Vec<_>>();
        WasmJitError(format!(
            "failed to instantiate wasm module {blocks:x?}: {}",
            describe(&err)
        ))
    })?;
    Ok(instance)
}

fn entry_function_from_instance(instance: &Instance) -> Result<js_sys::Function, WasmJitError> {
    let exports = instance.exports();
    let value = js_sys::Reflect::get(exports.as_ref(), &JsValue::from_str(BLOCKS_RUN_FUNCTION))
        .map_err(|_err| WasmJitError(format!("missing export entry point")))?;
    value
        .dyn_into()
        .map_err(|_| WasmJitError(format!("export entry point is not a function")))
}

fn gen_default_fast_lookup_table_entry() -> (u64, WasmFunction) {
    (
        u64::MAX,
        WasmFunction {
            handle: js_sys::Function::default(),
        },
    )
}
