use std::collections::HashMap;

use icicle_jit::CompilationTarget;
use strum::IntoEnumIterator;
use wasm_encoder::{
    CodeSection, EntityType, ExportKind, ExportSection, FunctionSection, ImportSection, MemoryType,
    Module, TypeSection, ValType,
};

use crate::WasmJit;
use crate::wasm_backend::wasm_function::CodeEmitionCtx;
use crate::wasm_backend::{
    BLOCKS_RUN_FUNCTION, ENV_MEMORY_NAME, ENV_NAME, WasmEnvFunction, WasmJitError,
};

pub fn build_module(
    jit: &mut WasmJit,
    target: &CompilationTarget,
    debug: bool,
) -> Result<Vec<u8>, WasmJitError> {
    let mut ctx = ModuleCreationCtx::new(jit, target, debug);
    ctx.declare_types();
    ctx.declare_imports();
    ctx.declare_function();
    ctx.declare_export();
    ctx.declare_code();
    Ok(ctx.finish())
}

pub struct ModuleCreationCtx<'a> {
    pub jit: &'a mut WasmJit,
    pub imports: Option<ImportSection>,
    pub current_type_id: u32,
    pub current_function_id: u32,
    pub types: Option<TypeSection>,
    pub function_entry_id: Option<u32>,
    pub function_first_block_id: Option<u32>,
    pub function_entry_type_id: Option<u32>,
    pub function_block_type_id: Option<u32>,
    pub functions: Option<FunctionSection>,
    pub code: Option<CodeSection>,
    pub exports: Option<ExportSection>,
    pub target: &'a CompilationTarget<'a>,
    pub debug: bool,
    // TODO delete this and make it inside JIT directly?
    pub local_blocks: Option<HashMap<usize, u32>>,
    // TODO this, I think, should be a single value per block
    pub entry_points: Option<HashMap<u64, u32>>,
}

impl<'a> ModuleCreationCtx<'a> {
    pub fn new(jit: &'a mut WasmJit, target: &'a CompilationTarget<'a>, debug: bool) -> Self {
        Self {
            jit,
            imports: None,
            current_type_id: 0,
            types: None,
            current_function_id: 0,
            function_entry_id: None,
            function_entry_type_id: None,
            function_block_type_id: None,
            function_first_block_id: None,
            functions: None,
            code: None,
            exports: None,
            target,
            debug,
            local_blocks: None,
            entry_points: None,
        }
    }

    pub fn declare_types(&mut self) {
        let types = self.types.get_or_insert_default();
        // declare import of global functions
        for func in WasmEnvFunction::iter() {
            let info = func.info();
            // imported global functions import
            types
                .ty()
                .function(info.parameters.iter().copied(), info.return_value);
            self.current_type_id += 1;
        }

        // create the type for function entry, AKA (cpu, addr) -> addr
        self.function_entry_type_id = Some(self.current_type_id);
        types
            .ty()
            .function([ValType::I64, ValType::I64], [ValType::I64]);
        self.current_type_id += 1;

        // create the type for function block, AKA (cpu) -> addr
        self.function_block_type_id = Some(self.current_type_id);
        types.ty().function([ValType::I64], [ValType::I64]);
        self.current_type_id += 1;
    }

    pub fn declare_imports(&mut self) {
        let imports = self.imports.get_or_insert_default();
        // declare import of global functions
        for (i, func) in WasmEnvFunction::iter().enumerate() {
            let info = func.info();
            // function name in the env obj, firt types are for import functions
            imports.import(
                ENV_NAME,
                info.name,
                EntityType::Function(i.try_into().unwrap()),
            );
            self.current_function_id += 1;
        }

        // import memory from host env
        imports.import(
            ENV_NAME,
            ENV_MEMORY_NAME,
            EntityType::Memory(MemoryType {
                minimum: 0,
                maximum: None,
                memory64: false,
                shared: false,
                page_size_log2: None,
            }),
        );
    }

    pub fn declare_function(&mut self) {
        let functions = self.functions.get_or_insert_default();

        self.function_entry_id = Some(self.current_function_id);
        functions.function(self.function_entry_type_id.unwrap());
        self.current_function_id += 1;
        // for each block, create two functions for each block, one for the fuel
        // calculation and other for the execution
        self.function_first_block_id = Some(self.current_function_id);
        let local_blocks = self.local_blocks.get_or_insert_default();
        let entry_points = self.entry_points.get_or_insert_default();
        for (id, block) in self.target.iter() {
            local_blocks.insert(id, self.current_function_id);
            if let Some(entry) = block.entry {
                entry_points.insert(entry, self.current_function_id);
            }
            functions.function(self.function_block_type_id.unwrap());
            self.current_function_id += 1;
            functions.function(self.function_block_type_id.unwrap());
            self.current_function_id += 1;
        }
    }

    pub fn declare_export(&mut self) {
        let exports = self.exports.get_or_insert_default();
        // only export the main entry function
        exports.export(
            BLOCKS_RUN_FUNCTION,
            ExportKind::Func,
            self.function_entry_id.unwrap(),
        );
    }

    pub fn declare_code(&mut self) {
        let mut ctx = CodeEmitionCtx::new(self);
        // TODO make the fuel calculation account for multiple blocks,
        // so a block sequency A -> B -> C, entering A will account for
        // cost(A) + cost(B) + cost(C), and only entry points will check
        // costs, not entering the block code itself.
        let entry = ctx.generate_entry();

        let functions: Vec<_> = self
            .target
            .iter()
            .enumerate()
            .flat_map(|(i, (block_id, block))| {
                let function_fuel_id =
                    self.function_first_block_id.unwrap() + u32::try_from(i * 2).unwrap();
                let function_code_id = function_fuel_id + 1;
                // create the function fuel check
                let fuel_check = ctx.generate_function_entry(block_id, block, function_code_id);

                // create the function code
                let code = ctx.generate_function_code(block_id, block);
                [fuel_check, code]
            })
            .collect();

        let code = self.code.get_or_insert_default();
        code.function(&entry);
        for function in functions {
            code.function(&function);
        }
    }

    pub fn finish(self) -> Vec<u8> {
        let mut module = Module::new();
        module.section(&self.types.unwrap());
        module.section(&self.imports.unwrap());
        module.section(&self.functions.unwrap());
        module.section(&self.exports.unwrap());
        module.section(&self.code.unwrap());
        // FEATURE: make use of BranchHints
        // FEATURE: check if LinkingSection is stable and widespred, if so impl

        module.finish()
    }
}
