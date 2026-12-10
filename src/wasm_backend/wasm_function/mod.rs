use icicle_cpu::lifter::{Block, BlockExit, Target};
use icicle_cpu::{ExceptionCode, InternalError};
use icicle_jit::custom_backend::{
    CPU_BLOCK_ID_OFFSET, CPU_BLOCK_OFFSET, CPU_FUEL_REMAINING_OFFSET,
};
use wasm_encoder::{BlockType, Function, Instruction, MemArg, ValType};

use crate::wasm_backend::{
    MEMORY_HOST, PARAM_ADDR, PARAM_CPU, WasmEnvFunction, wasm_module::ModuleCreationCtx,
};

mod ops;

pub struct CodeEmitionCtx<'a> {
    module_ctx: &'a ModuleCreationCtx<'a>,
    instructions: Vec<Instruction<'a>>,
    // TODO have locals being created on demand
}

#[derive(Debug, Clone, Copy)]
pub enum InstructionError {
    UnimplementedInstruction,
    UnexpectedInstruction,
    InvalidInstruction,
    InvalidValueSize,
}

impl<'a> CodeEmitionCtx<'a> {
    pub fn new(module_ctx: &'a ModuleCreationCtx<'a>) -> Self {
        Self {
            module_ctx,
            instructions: vec![],
        }
    }

    fn add_instr(&mut self, instr: Instruction<'a>) {
        self.instructions.push(instr);
    }

    pub fn generate_entry(&mut self) -> Function {
        self.emit_entry();
        self.generate_function_section()
    }

    pub fn generate_function_entry(
        &mut self,
        block_id: usize,
        block: &Block,
        function_code_id: u32,
    ) -> Function {
        self.emit_fuel_check_and_call_func(block_id, block, function_code_id);
        self.generate_function_section()
    }

    pub fn generate_function_code(&mut self, block_id: usize, block: &Block) -> Function {
        self.emit_code(block_id, block);
        self.generate_function_section()
    }

    fn generate_function_section(&mut self) -> Function {
        let mut function =
            Function::new([(1, ValType::I32), (1, ValType::I64), (1, ValType::V128)]);
        for instruction in self.instructions.drain(..) {
            function.instruction(&instruction);
        }
        // implicit function end block
        function.instruction(&Instruction::End);
        function
    }

    fn emit_entry(&mut self) {
        let blocks = self
            .module_ctx
            .target
            .iter()
            .enumerate()
            .filter_map(|(i, (_block_id, block))| block.entry.map(|entry| (i, entry)));
        for (i, entry_point) in blocks {
            if self.module_ctx.debug {
                self.add_instr(Instruction::LocalGet(PARAM_CPU));
                self.add_instr(Instruction::LocalGet(PARAM_ADDR));
                self.add_instr(Instruction::I32Const(1));
                self.add_instr(Instruction::Call(WasmEnvFunction::LogCpu as u32));
            }

            self.add_instr(Instruction::LocalGet(PARAM_ADDR));
            self.add_instr(Instruction::I64Const(entry_point as i64));
            self.add_instr(Instruction::I64Eq);
            self.add_instr(Instruction::If(BlockType::Empty));

            self.add_instr(Instruction::LocalGet(PARAM_CPU));
            self.add_instr(Instruction::ReturnCall(
                self.module_ctx.function_first_block_id.unwrap() + u32::try_from(i * 2).unwrap(),
            ));
            self.add_instr(Instruction::End);
        }
        // if the addr don't match any, return an error
        self.emit_exception_write_const(
            ExceptionCode::InvalidTarget,
            InternalError::CorruptedBlockMap as u64,
        );
        self.add_instr(Instruction::LocalGet(PARAM_ADDR));
        self.add_instr(Instruction::Return);
    }

    fn emit_fuel_check_and_call_func(
        &mut self,
        block_id: usize,
        block: &icicle_cpu::lifter::Block,
        function_code_idx: u32,
    ) {
        let fuel = MemArg {
            offset: CPU_FUEL_REMAINING_OFFSET.try_into().unwrap(),
            align: 0,
            memory_index: MEMORY_HOST,
        };
        // change the current block in cpu
        self.emit_block_change(block_id.try_into().unwrap(), block.start);

        if self.module_ctx.debug {
            self.add_instr(Instruction::LocalGet(PARAM_CPU));
            self.add_instr(Instruction::I64Const(block.start as i64));
            self.add_instr(Instruction::I32Const(2));
            self.add_instr(Instruction::Call(WasmEnvFunction::LogCpu as u32));
        }

        self.emit_cpu_for_load_store();
        self.add_instr(Instruction::I64Load(fuel));
        self.add_instr(Instruction::I64Const(block.num_instructions.into()));
        self.add_instr(Instruction::I64LtU);
        self.add_instr(Instruction::If(BlockType::Empty));
        // if not enough fuel, regress to interpreter
        self.emit_block_offset_write(0);
        self.emit_exception_write_const(
            ExceptionCode::InstructionLimit,
            InternalError::SwitchToInterpreter as u64,
        );
        self.add_instr(Instruction::I64Const(block.start as i64));
        self.add_instr(Instruction::Return);
        self.add_instr(Instruction::End);

        // otherwise just subtract from the fuel and jmp to the function code
        self.emit_cpu_for_load_store();
        self.emit_cpu_for_load_store();
        self.add_instr(Instruction::I64Load(fuel));
        self.add_instr(Instruction::I64Const(block.num_instructions.into()));
        self.add_instr(Instruction::I64Sub);
        self.add_instr(Instruction::I64Store(fuel));
        self.add_instr(Instruction::LocalGet(PARAM_CPU));
        self.add_instr(Instruction::ReturnCall(function_code_idx));
    }

    pub fn emit_block_change(&mut self, block_id: u64, addr: u64) {
        self.emit_block_id_write(block_id);
        // start at the start of the block
        self.emit_block_offset_write(0);
        // when changing blocks we also start a new instruction
        self.emit_write_pc(addr).unwrap();
    }

    pub fn emit_block_change_undefined(&mut self) {
        // value used for undefine blocks
        self.emit_block_id_write(u64::MAX);
        // start at the start of the block
        self.emit_block_offset_write(0);
    }

    fn emit_block_id_write(&mut self, block_id: u64) {
        self.emit_cpu_for_load_store();
        self.add_instr(Instruction::I64Const(block_id as i64));
        self.add_instr(Instruction::I64Store(MemArg {
            offset: CPU_BLOCK_ID_OFFSET.try_into().unwrap(),
            align: 0,
            memory_index: MEMORY_HOST,
        }));
    }

    pub fn emit_block_offset_write(&mut self, offset: usize) {
        self.emit_cpu_for_load_store();
        self.add_instr(Instruction::I64Const(u64::try_from(offset).unwrap() as i64));
        self.add_instr(Instruction::I64Store(MemArg {
            offset: CPU_BLOCK_OFFSET.try_into().unwrap(),
            align: 0,
            memory_index: MEMORY_HOST,
        }));
    }

    fn emit_code(&mut self, _block_id: usize, block: &Block) {
        if self.module_ctx.debug {
            self.add_instr(Instruction::LocalGet(PARAM_CPU));
            self.add_instr(Instruction::I64Const(block.start as i64));
            self.add_instr(Instruction::I32Const(3));
            self.add_instr(Instruction::Call(WasmEnvFunction::LogCpu as u32));
        }

        let mut current_addr = block.start;
        for (i, instr) in block.pcode.instructions.iter().enumerate() {
            self.emit_instruction(&mut current_addr, i, instr);
        }

        match self.emit_code_block_exit(block, current_addr) {
            Ok(()) => {}
            // TODO check for error types
            Err(_) => {
                // unknown next block
                self.emit_exception_write_const(
                    ExceptionCode::InvalidTarget,
                    InternalError::CorruptedBlockMap as u64,
                );
                self.add_instr(Instruction::I64Const(current_addr as i64));
                self.add_instr(Instruction::Return);
            }
        }
    }

    fn emit_code_block_exit(
        &mut self,
        block: &Block,
        current_addr: u64,
    ) -> Result<(), InstructionError> {
        // NOTE icicle-vm check this value, if is not zero it assume we returned
        // mid block
        match block.exit {
            BlockExit::Jump { target } => {
                self.emit_jmp_target_or_return_it(target, current_addr)?;
            }
            BlockExit::Branch {
                cond,
                target,
                fallthrough,
            } => {
                self.emit_value(cond)?;
                self.add_instr(Instruction::If(BlockType::Empty));
                self.emit_jmp_target_or_return_it(target, current_addr)?;
                self.add_instr(Instruction::Else);
                self.emit_jmp_target_or_return_it(fallthrough, current_addr)?;
                self.add_instr(Instruction::End);
                self.add_instr(Instruction::Unreachable);
            }
            BlockExit::Call {
                target,
                fallthrough: _,
            } => {
                // TODO if shawdow stack enabled, push to it from it
                self.emit_block_change_undefined();
                self.emit_icicle_addr(target)?;
                self.add_instr(Instruction::Return);
            }
            BlockExit::Return { target } => {
                // TODO if shawdow stack enabled, pop from it
                self.emit_block_change_undefined();
                self.emit_icicle_addr(target)?;
                self.add_instr(Instruction::Return);
            }
        }
        Ok(())
    }

    fn emit_jmp_target_or_return_it(
        &mut self,
        target: Target,
        current_addr: u64,
    ) -> Result<(), InstructionError> {
        match target {
            Target::Internal(idx_block) => {
                if let Some(fun_idx) = self
                    .module_ctx
                    .local_blocks
                    .as_ref()
                    .unwrap()
                    .get(&idx_block)
                    .copied()
                {
                    self.add_instr(Instruction::LocalGet(PARAM_CPU));
                    self.add_instr(Instruction::ReturnCall(fun_idx));
                } else {
                    self.emit_block_change(idx_block.try_into().unwrap(), current_addr);
                    self.emit_exception_write_const(ExceptionCode::InvalidTarget, idx_block as u64);
                    self.add_instr(Instruction::I64Const(current_addr as i64));
                    self.add_instr(Instruction::Return);
                }
            }
            Target::Invalid(_, addr) => {
                // TODO how to handle? Just return the address and let icicle-vm
                // to handle that?
                self.emit_block_change_undefined();
                self.add_instr(Instruction::I64Const(addr as i64));
                self.add_instr(Instruction::Return);
            }
            Target::External(target) => {
                // if a const try to find/jump directly to the block
                if let pcode::Value::Const(addr, _) = target {
                    if let Some(fun_idx) = self.module_ctx.entry_points.as_ref().unwrap().get(&addr)
                    {
                        self.add_instr(Instruction::LocalGet(PARAM_CPU));
                        self.add_instr(Instruction::ReturnCall(*fun_idx));
                        return Ok(());
                    }
                }
                // otherwise just return target as addr
                self.emit_block_change_undefined();
                self.emit_icicle_addr(target)?;
                self.add_instr(Instruction::Return);
            }
        }
        Ok(())
    }
}
