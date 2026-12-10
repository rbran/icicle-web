use std::mem::offset_of;

use icicle_cpu::{Cpu, ExceptionCode, Regs};
use icicle_jit::custom_backend::{CPU_EXCEPTION_CODE_OFFSET, CPU_EXCEPTION_VALUE_OFFSET};
use pcode::PcodeDisplay;
use wasm_encoder::{BlockType, Instruction, MemArg, ValType};

use crate::wasm_backend::{
    LOCAL_TMP_I32, LOCAL_TMP_I64, LOCAL_TMP_V128, MEMORY_HOST, PARAM_CPU, WasmEnvFunction,
    wasm_function::{CodeEmitionCtx, InstructionError},
};

fn varnode_memarg(varnode: pcode::VarNode) -> MemArg {
    MemArg {
        offset: reg_offset(varnode),
        align: 0,
        memory_index: MEMORY_HOST,
    }
}

fn arg_memarg(id: u16) -> MemArg {
    MemArg {
        offset: arg_offset(id),
        align: 0,
        memory_index: MEMORY_HOST,
    }
}

/// Byte offset of `var` within the `Cpu` struct.
pub fn reg_offset(varnode: pcode::VarNode) -> u64 {
    (offset_of!(Cpu, regs) + Regs::var_offset(varnode) as usize)
        .try_into()
        .unwrap()
}

pub fn arg_offset(id: u16) -> u64 {
    let arg_offset = id as usize * std::mem::size_of::<u128>();
    (offset_of!(Cpu, args) + arg_offset).try_into().unwrap()
}

impl<'a> CodeEmitionCtx<'a> {
    pub fn emit_cpu_for_load_store(&mut self) {
        self.add_instr(Instruction::LocalGet(PARAM_CPU));
        #[cfg(target_arch = "wasm32")]
        self.add_instr(Instruction::I32WrapI64);
    }

    pub fn emit_exception_write(
        &mut self,
        code: pcode::Value,
        error: pcode::Value,
    ) -> Result<(), InstructionError> {
        self.emit_cpu_for_load_store();
        self.emit_unsigned_resize(code.size().into(), 4, |sink| sink.emit_value(code))?;
        self.add_instr(Instruction::I32Store(MemArg {
            offset: CPU_EXCEPTION_CODE_OFFSET.try_into().unwrap(),
            align: 0,
            memory_index: MEMORY_HOST,
        }));
        self.emit_cpu_for_load_store();
        self.emit_unsigned_resize(error.size().into(), 8, |sink| sink.emit_value(error))?;
        self.add_instr(Instruction::I64Store(MemArg {
            offset: CPU_EXCEPTION_VALUE_OFFSET.try_into().unwrap(),
            align: 0,
            memory_index: MEMORY_HOST,
        }));
        Ok(())
    }

    pub fn emit_exception_write_const(&mut self, code: ExceptionCode, error: u64) {
        self.emit_cpu_for_load_store();
        self.add_instr(Instruction::I32Const(code as u32 as i32));
        self.add_instr(Instruction::I32Store(MemArg {
            offset: CPU_EXCEPTION_CODE_OFFSET.try_into().unwrap(),
            align: 0,
            memory_index: MEMORY_HOST,
        }));
        self.emit_cpu_for_load_store();
        self.add_instr(Instruction::I64Const(error as i64));
        self.add_instr(Instruction::I64Store(MemArg {
            offset: CPU_EXCEPTION_VALUE_OFFSET.try_into().unwrap(),
            align: 0,
            memory_index: MEMORY_HOST,
        }));
    }

    /// Emits `inst`, falling back to the interpreter when it is not supported by the wasm code
    /// generator.
    pub fn emit_instruction(
        &mut self,
        current_addr: &mut u64,
        current_offset: usize,
        inst: &pcode::Instruction,
    ) {
        // TODO improve speed by not storing registers after each instruction
        // instead use locals, only before exiting store all the values.
        // NOTE this will be problematic if interpret is used, because the interpret
        // function will be unaware of locals.
        self.emit_block_offset_write(current_offset);
        let pre_instruction_len = self.instructions.len();
        match self.emit_wasm_instruction(current_addr, current_offset, inst) {
            Ok(()) => {}
            // TODO improve the jit implementation to allow more sizes of values
            Err(InstructionError::InvalidValueSize)
            | Err(InstructionError::UnimplementedInstruction) => {
                // discard any incomplete instruction
                self.instructions.truncate(pre_instruction_len);
                // run the interpret version
                self.emit_interpret(*current_addr, current_offset, inst);
            }
            Err(InstructionError::InvalidInstruction) => {
                self.emit_exception_write_const(ExceptionCode::InvalidInstruction, 0);
                self.add_instr(Instruction::I64Const(*current_addr as i64));
                self.add_instr(Instruction::Return);
            }

            Err(InstructionError::UnexpectedInstruction) => {
                todo!("instr: {:?}", inst.display(&()));
            }
        }
    }

    /// Emits a call to the host `interpret` function, which executes `inst` in the interpreter.
    fn emit_interpret(
        &mut self,
        _current_addr: u64,
        _current_offset: usize,
        inst: &pcode::Instruction,
    ) {
        // The CPU state is kept in linear memory, so there is no register cache to flush before
        // handing the instruction to the interpreter.
        self.add_instr(Instruction::LocalGet(PARAM_CPU));
        for word in icicle_jit::runtime::pack_instruction(*inst) {
            self.add_instr(Instruction::I64Const(word as i64));
        }
        self.add_instr(Instruction::Call(WasmEnvFunction::Interpret as u32));
    }

    /// Tries to emit `inst` as real wasm instructions. Returns `false` if the operation is not
    /// supported and should fall back to `run_op`.
    fn emit_wasm_instruction(
        &mut self,
        current_addr: &mut u64,
        current_offset: usize,
        inst: &pcode::Instruction,
    ) -> Result<(), InstructionError> {
        let a = inst.inputs.first();
        let b = inst.inputs.second();
        let out = inst.output;

        match inst.op {
            pcode::Op::InstructionMarker => {
                *current_addr = match a {
                    pcode::Value::Var(_) => todo!(),
                    pcode::Value::Const(addr, _) => addr,
                };
                // NOTE this is unecessary for the first instruction on the block
                // because the function fuel check already update this.
                if current_offset != 0 {
                    self.emit_write_pc(*current_addr)?;
                }
            }
            pcode::Op::Copy => self.emit_store(out, false, |sink| sink.emit_value(a))?,
            pcode::Op::IntAdd => {
                self.emit_binop(a, b, out, Instruction::I32Add, Instruction::I64Add)?
            }
            pcode::Op::IntSub => {
                self.emit_binop(a, b, out, Instruction::I32Sub, Instruction::I64Sub)?
            }
            pcode::Op::IntCarry => self.emit_int_carry(a, b, out)?,
            pcode::Op::IntSignedCarry => self.emit_int_carry_signed(a, b, out)?,
            pcode::Op::IntSignedBorrow => self.emit_int_signed_borrow(a, b, out)?,
            pcode::Op::IntAnd => {
                self.emit_binop(a, b, out, Instruction::I32And, Instruction::I64And)?
            }
            pcode::Op::IntOr => {
                self.emit_binop(a, b, out, Instruction::I32Or, Instruction::I64Or)?
            }
            pcode::Op::IntXor => {
                self.emit_binop(a, b, out, Instruction::I32Xor, Instruction::I64Xor)?
            }
            pcode::Op::IntMul => {
                self.emit_binop(a, b, out, Instruction::I32Mul, Instruction::I64Mul)?
            }
            pcode::Op::IntEqual => {
                self.emit_binop_out_i32(a, b, out, Instruction::I32Eq, Instruction::I64Eq)?
            }
            pcode::Op::IntNotEqual => {
                self.emit_binop_out_i32(a, b, out, Instruction::I32Ne, Instruction::I64Ne)?
            }
            pcode::Op::IntLess => {
                self.emit_binop_out_i32(a, b, out, Instruction::I32LtU, Instruction::I64LtU)?
            }
            pcode::Op::IntSignedLess => {
                self.emit_binop_out_i32(a, b, out, Instruction::I32LtS, Instruction::I64LtS)?
            }
            pcode::Op::IntLessEqual => {
                self.emit_binop_out_i32(a, b, out, Instruction::I32LeU, Instruction::I64LeU)?
            }
            pcode::Op::IntSignedLessEqual => {
                self.emit_binop_out_i32(a, b, out, Instruction::I32LeS, Instruction::I64LeS)?
            }
            pcode::Op::BoolNot => self.emit_uniop_assimetric(
                a,
                out,
                4,
                false,
                Instruction::I32Eqz,
                Instruction::I64Eqz,
            )?,
            // TODO what is the diference between nots?
            pcode::Op::IntNot | pcode::Op::IntNegate => self.emit_bit_negation(a, out)?,
            pcode::Op::ZeroExtend => self.emit_zero_extend(a, out)?,
            pcode::Op::SignExtend => self.emit_sign_extend(a, out)?,
            pcode::Op::IntCountOnes => self.emit_count_ones(a, out)?,
            pcode::Op::IntCountLeadingZeroes => self.emit_count_leading_zeroes(a, out)?,
            pcode::Op::Exception => {
                self.emit_exception_write(a, b)?;
                self.add_instr(Instruction::I64Const(*current_addr as i64));
                self.add_instr(Instruction::Return);
            }
            pcode::Op::BoolAnd => {
                self.emit_binop(a, b, out, Instruction::I32And, Instruction::I64And)?
            }
            pcode::Op::BoolOr => {
                self.emit_binop(a, b, out, Instruction::I32Or, Instruction::I64Or)?
            }
            pcode::Op::BoolXor => {
                self.emit_binop(a, b, out, Instruction::I32Xor, Instruction::I64Xor)?
            }
            pcode::Op::Select(cond_var) => self.emit_select(a, b, out, cond_var)?,
            pcode::Op::IntDiv => self.emit_div(a, b, out, false, false, *current_addr)?,
            pcode::Op::IntSignedDiv => self.emit_div(a, b, out, true, false, *current_addr)?,
            pcode::Op::IntRem => self.emit_div(a, b, out, false, true, *current_addr)?,
            pcode::Op::IntSignedRem => self.emit_div(a, b, out, true, true, *current_addr)?,
            pcode::Op::IntLeft => self.emit_shift(
                a,
                b,
                out,
                Instruction::I32Shl,
                Instruction::I64Shl,
                false,
                true,
            )?,
            pcode::Op::IntRight => self.emit_shift(
                a,
                b,
                out,
                Instruction::I32ShrU,
                Instruction::I64ShrU,
                false,
                true,
            )?,
            pcode::Op::IntSignedRight => self.emit_shift(
                a,
                b,
                out,
                Instruction::I32ShrS,
                Instruction::I64ShrS,
                true,
                false,
            )?,
            pcode::Op::IntRotateLeft => {
                self.emit_rotate(a, b, out, Instruction::I32Rotl, Instruction::I64Rotl)?
            }
            pcode::Op::IntRotateRight => {
                self.emit_rotate(a, b, out, Instruction::I32Rotr, Instruction::I64Rotr)?
            }
            pcode::Op::FloatAdd => {
                self.emit_float_binop(a, b, out, Instruction::F32Add, Instruction::F64Add)?
            }
            pcode::Op::FloatSub => {
                self.emit_float_binop(a, b, out, Instruction::F32Sub, Instruction::F64Sub)?
            }
            pcode::Op::FloatMul => {
                self.emit_float_binop(a, b, out, Instruction::F32Mul, Instruction::F64Mul)?
            }
            pcode::Op::FloatDiv => {
                self.emit_float_binop(a, b, out, Instruction::F32Div, Instruction::F64Div)?
            }
            pcode::Op::FloatNegate => {
                self.emit_float_uniop(a, out, Instruction::F32Neg, Instruction::F64Neg)?
            }
            pcode::Op::FloatAbs => {
                self.emit_float_uniop(a, out, Instruction::F32Abs, Instruction::F64Abs)?
            }
            pcode::Op::FloatSqrt => {
                self.emit_float_uniop(a, out, Instruction::F32Sqrt, Instruction::F64Sqrt)?
            }
            pcode::Op::FloatCeil => {
                self.emit_float_uniop(a, out, Instruction::F32Ceil, Instruction::F64Ceil)?
            }
            pcode::Op::FloatFloor => {
                self.emit_float_uniop(a, out, Instruction::F32Floor, Instruction::F64Floor)?
            }
            pcode::Op::FloatRound => {
                self.emit_float_uniop(a, out, Instruction::F32Nearest, Instruction::F64Nearest)?
            }
            pcode::Op::FloatIsNan => self.emit_float_is_nan(a, out)?,
            pcode::Op::FloatEqual => {
                self.emit_float_cmp(a, b, out, Instruction::F32Eq, Instruction::F64Eq)?
            }
            pcode::Op::FloatNotEqual => {
                self.emit_float_cmp(a, b, out, Instruction::F32Ne, Instruction::F64Ne)?
            }
            pcode::Op::FloatLess => {
                self.emit_float_cmp(a, b, out, Instruction::F32Lt, Instruction::F64Lt)?
            }
            pcode::Op::FloatLessEqual => {
                self.emit_float_cmp(a, b, out, Instruction::F32Le, Instruction::F64Le)?
            }
            pcode::Op::IntToFloat => self.emit_int_to_float(a, out, false)?,
            pcode::Op::UintToFloat => self.emit_int_to_float(a, out, true)?,
            pcode::Op::FloatToFloat => self.emit_float_to_float(a, out)?,
            pcode::Op::FloatToInt => self.emit_float_to_int(a, out)?,

            pcode::Op::Arg(arg_id) => self.emit_store_arg(a, arg_id)?,

            pcode::Op::PcodeOp(_id) => {
                self.emit_interpret(*current_addr, current_offset, inst);
            }

            pcode::Op::Load(id) => match id {
                pcode::RAM_SPACE => self.emit_ram_load(a, out)?,
                _ => return Err(InstructionError::UnimplementedInstruction),
            },
            pcode::Op::Store(id) => match id {
                pcode::RAM_SPACE => self.emit_ram_store(a, b)?,
                _ => return Err(InstructionError::UnimplementedInstruction),
            },
            pcode::Op::Hook(_) | pcode::Op::HookIf(_) => {
                return Err(InstructionError::UnimplementedInstruction);
            }

            // should have being removed by the lifter
            pcode::Op::Subpiece(_)
            | pcode::Op::MultiEqual
            | pcode::Op::TracerLoad(_)
            | pcode::Op::TracerStore(_)
            | pcode::Op::Indirect
            | pcode::Op::Branch(_)
            | pcode::Op::PcodeBranch(_)
            | pcode::Op::PcodeLabel(_) => return Err(InstructionError::UnexpectedInstruction),

            pcode::Op::Invalid => return Err(InstructionError::InvalidInstruction),
        }
        Ok(())
    }

    pub fn emit_write_pc(&mut self, current_addr: u64) -> Result<(), InstructionError> {
        self.emit_store(self.module_ctx.jit.reg_pc, false, |sink| {
            match sink.module_ctx.jit.reg_pc.size {
                16 => sink.add_instr(Instruction::V128Const(current_addr.into())),
                8 => sink.add_instr(Instruction::I64Const(current_addr as i64)),
                1 | 2 | 4 => sink.add_instr(Instruction::I32Const(current_addr as i32)),
                _ => return Err(InstructionError::InvalidValueSize),
            }
            Ok(())
        })
    }

    /// Loads `var` from the guest register file, leaving it on the stack.
    pub fn emit_load(&mut self, var: pcode::VarNode) -> Result<(), InstructionError> {
        let memarg = varnode_memarg(var);
        self.emit_cpu_for_load_store();
        match var.size {
            1 => self.add_instr(Instruction::I32Load8U(memarg)),
            2 => self.add_instr(Instruction::I32Load16U(memarg)),
            4 => self.add_instr(Instruction::I32Load(memarg)),
            8 => self.add_instr(Instruction::I64Load(memarg)),
            16 => self.add_instr(Instruction::V128Load(memarg)),
            _ => return Err(InstructionError::InvalidValueSize),
        };
        Ok(())
    }

    /// Stores the value on the stack into `var` in the guest register file.
    pub fn emit_store(
        &mut self,
        var: pcode::VarNode,
        float: bool,
        value_emit: impl FnOnce(&mut CodeEmitionCtx<'_>) -> Result<(), InstructionError>,
    ) -> Result<(), InstructionError> {
        let memarg = varnode_memarg(var);
        self.emit_cpu_for_load_store();
        value_emit(self)?;
        match (var.size, float) {
            (1, false) => self.add_instr(Instruction::I32Store8(memarg)),
            (2, false) => self.add_instr(Instruction::I32Store16(memarg)),
            (4, false) => self.add_instr(Instruction::I32Store(memarg)),
            (8, false) => self.add_instr(Instruction::I64Store(memarg)),
            (4, true) => self.add_instr(Instruction::F32Store(memarg)),
            (8, true) => self.add_instr(Instruction::F64Store(memarg)),
            (16, false) => self.add_instr(Instruction::V128Store(memarg)),
            _ => return Err(InstructionError::InvalidValueSize),
        }
        Ok(())
    }

    /// Stores the value on the stack into `var` in the guest register file.
    pub fn emit_store_arg(&mut self, var: pcode::Value, id: u16) -> Result<(), InstructionError> {
        let memarg = arg_memarg(id);
        self.emit_cpu_for_load_store();
        self.emit_unsigned_resize(var.size().into(), 16, |sink| sink.emit_value(var))?;
        self.add_instr(Instruction::V128Store(memarg));
        Ok(())
    }

    /// Loads a value from guest RAM through the host MMU.
    ///
    /// The MMU performs the TLB lookup and page-permission checks, so this simply forwards the
    /// guest address to the matching host `loadN` function and stores the returned value into
    /// `out`. On a fault the host records the exception in the CPU state; the value returned is
    /// zero and the VM will observe the exception once the block exits.
    pub fn emit_ram_load(
        &mut self,
        addr: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        let func = match out.size {
            1 => WasmEnvFunction::Load8,
            2 => WasmEnvFunction::Load16,
            4 => WasmEnvFunction::Load32,
            8 => WasmEnvFunction::Load64,
            // We can't use a Load128 yet, Javascript in some browsers have
            // problems converting i128 into wasm v128
            16 => {
                return self.emit_store(out, false, |sink| {
                    sink.add_instr(Instruction::V128Const(0));
                    sink.add_instr(Instruction::LocalGet(PARAM_CPU));
                    sink.emit_icicle_addr(addr)?;
                    sink.add_instr(Instruction::Call(WasmEnvFunction::Load64 as u32));
                    sink.add_instr(Instruction::I64x2ReplaceLane(0));

                    sink.add_instr(Instruction::LocalGet(PARAM_CPU));
                    sink.emit_icicle_addr(addr)?;
                    sink.add_instr(Instruction::I64Const(8));
                    sink.add_instr(Instruction::I64Add);
                    sink.add_instr(Instruction::Call(WasmEnvFunction::Load64 as u32));
                    sink.add_instr(Instruction::I64x2ReplaceLane(1));
                    Ok(())
                });
            }
            _ => return Err(InstructionError::InvalidValueSize),
        };
        self.emit_store(out, false, |sink| {
            sink.add_instr(Instruction::LocalGet(PARAM_CPU));
            sink.emit_icicle_addr(addr)?;
            sink.add_instr(Instruction::Call(func as u32));
            Ok(())
        })
    }

    /// Stores a value into guest RAM through the host MMU.
    ///
    /// The value is emitted with its natural wasm type (i32 for sizes <= 4, i64 for size 8), which
    /// matches the corresponding host `storeN` signature. As with loads, faults are recorded in the
    /// CPU exception state by the host function.
    pub fn emit_ram_store(
        &mut self,
        addr: pcode::Value,
        value: pcode::Value,
    ) -> Result<(), InstructionError> {
        let func = match value.size() {
            1 => WasmEnvFunction::Store8,
            2 => WasmEnvFunction::Store16,
            4 => WasmEnvFunction::Store32,
            8 => WasmEnvFunction::Store64,
            // We can't use a Store128 yet, Javascript in some browsers have
            // problems converting i128 into wasm v128
            16 => {
                self.add_instr(Instruction::LocalGet(PARAM_CPU));
                self.emit_icicle_addr(addr)?;
                self.emit_value(value)?;
                self.add_instr(Instruction::LocalTee(LOCAL_TMP_V128 + 1));
                self.add_instr(Instruction::I64x2ExtractLane(0));
                self.add_instr(Instruction::Call(WasmEnvFunction::Store64 as u32));

                self.add_instr(Instruction::LocalGet(PARAM_CPU));
                self.emit_icicle_addr(addr)?;
                self.add_instr(Instruction::I64Const(8));
                self.add_instr(Instruction::I64Add);
                self.add_instr(Instruction::LocalGet(LOCAL_TMP_V128 + 1));
                self.add_instr(Instruction::I64x2ExtractLane(1));
                self.add_instr(Instruction::Call(WasmEnvFunction::Store64 as u32));
                return Ok(());
            }
            _ => return Err(InstructionError::InvalidValueSize),
        };
        self.add_instr(Instruction::LocalGet(PARAM_CPU));
        self.emit_icicle_addr(addr)?;
        self.emit_value(value)?;
        self.add_instr(Instruction::Call(func as u32));
        Ok(())
    }

    /// Emits a value with its natural wasm type (i32 for sizes <= 4, i64 for size 8).
    pub fn emit_value(&mut self, value: pcode::Value) -> Result<(), InstructionError> {
        match value {
            pcode::Value::Const(value, 0..=4) => {
                self.add_instr(Instruction::I32Const(value as i32))
            }
            pcode::Value::Const(value, 8) => self.add_instr(Instruction::I64Const(value as i64)),
            pcode::Value::Const(value, 16) => self.add_instr(Instruction::V128Const(value.into())),
            pcode::Value::Const(_, _) => return Err(InstructionError::InvalidValueSize),
            pcode::Value::Var(var) => self.emit_load(var)?,
        }
        Ok(())
    }

    /// Emit a i64 with the value
    pub fn emit_icicle_addr(&mut self, value: pcode::Value) -> Result<(), InstructionError> {
        match value {
            pcode::Value::Const(value, _) => {
                self.add_instr(Instruction::I64Const(value as i64));
            }
            pcode::Value::Var(var) => {
                self.emit_unsigned_resize(var.size.into(), 8, |sink| sink.emit_load(var))?;
            }
        }
        Ok(())
    }

    pub fn emit_binop(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
    ) -> Result<(), InstructionError> {
        self.emit_binop_assimetric(a, b, out, a.size().into(), false, op32, op64)
    }

    pub fn emit_binop_out_i32(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
    ) -> Result<(), InstructionError> {
        self.emit_binop_assimetric(a, b, out, 4, false, op32, op64)
    }

    pub fn emit_binop_assimetric(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        result_size: u32,
        signed: bool,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
    ) -> Result<(), InstructionError> {
        let emit_value = |sink: &mut CodeEmitionCtx<'_>| {
            sink.emit_value(a)?;
            sink.emit_value(b)?;
            match (a.size(), b.size()) {
                (1, 1) | (2, 2) | (4, 4) => sink.add_instr(op32),
                (8, 8) => sink.add_instr(op64),
                (16, 16) => return Err(InstructionError::UnimplementedInstruction),
                _ => return Err(InstructionError::InvalidValueSize),
            }
            Ok(())
        };
        self.emit_store(out, false, |sink| {
            if signed {
                sink.emit_signed_resize(result_size, out.size.into(), emit_value)
            } else {
                sink.emit_unsigned_resize(result_size, out.size.into(), emit_value)
            }
        })
    }

    pub fn emit_uniop_assimetric(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
        result_size: u32,
        signed: bool,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
    ) -> Result<(), InstructionError> {
        let emit_value = |sink: &mut CodeEmitionCtx<'_>| {
            sink.emit_value(a)?;
            match a.size() {
                1 | 2 | 4 => sink.add_instr(op32),
                8 => sink.add_instr(op64),
                16 => return Err(InstructionError::UnimplementedInstruction),
                _ => return Err(InstructionError::InvalidValueSize),
            }
            Ok(())
        };
        self.emit_store(out, false, |sink| {
            if signed {
                sink.emit_signed_resize(result_size, out.size.into(), emit_value)
            } else {
                sink.emit_unsigned_resize(result_size, out.size.into(), emit_value)
            }
        })
    }

    pub fn emit_int_carry(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        match (a.size(), b.size()) {
            // with i32 then just use i64
            (4, 4) => self.emit_store(out, false, |sink| {
                sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                    sink.emit_value(a)?;
                    sink.add_instr(Instruction::I64ExtendI32U);
                    sink.emit_value(b)?;
                    sink.add_instr(Instruction::I64ExtendI32U);
                    sink.add_instr(Instruction::I64Add);
                    sink.add_instr(Instruction::I64Const(u64::from(u32::MAX) as i64));
                    sink.add_instr(Instruction::I64GtU);
                    Ok(())
                })
            }),
            (8, 8) => {
                // TODO use V128?
                // add the lower half, then the upper half
                self.emit_store(out, false, |sink| {
                    // check carry for lower part
                    sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                        sink.emit_value(a)?;
                        sink.add_instr(Instruction::I64Const(u64::from(u32::MAX) as i64));
                        sink.add_instr(Instruction::I64And);
                        sink.emit_value(b)?;
                        sink.add_instr(Instruction::I64Const(u64::from(u32::MAX) as i64));
                        sink.add_instr(Instruction::I64And);
                        sink.add_instr(Instruction::I64Add);
                        sink.add_instr(Instruction::I64Const(32));
                        sink.add_instr(Instruction::I64ShrU);

                        // add the higher part
                        sink.emit_value(a)?;
                        sink.add_instr(Instruction::I64Const(32));
                        sink.add_instr(Instruction::I64ShrU);
                        sink.emit_value(b)?;
                        sink.add_instr(Instruction::I64Const(32));
                        sink.add_instr(Instruction::I64ShrU);
                        sink.add_instr(Instruction::I64Add);

                        // add the carry from the higher part
                        sink.add_instr(Instruction::I64Add);
                        sink.add_instr(Instruction::I64Const(u64::from(u32::MAX) as i64));
                        // check if it overflows
                        sink.add_instr(Instruction::I64GtU);
                        Ok(())
                    })
                })
            }
            (16, 16) => Err(InstructionError::UnimplementedInstruction),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    pub fn emit_int_carry_signed(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        match (a.size(), b.size()) {
            // with i32 then just use i64
            (4, 4) => self.emit_store(out, false, |sink| {
                sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                    sink.emit_value(a)?;
                    sink.add_instr(Instruction::I64ExtendI32S);
                    sink.emit_value(b)?;
                    sink.add_instr(Instruction::I64ExtendI32S);
                    sink.add_instr(Instruction::I64Add);
                    sink.add_instr(Instruction::LocalTee(LOCAL_TMP_I64 + 1));
                    sink.add_instr(Instruction::I64Const(i32::MIN.into()));
                    sink.add_instr(Instruction::I64LtS);
                    sink.add_instr(Instruction::LocalGet(LOCAL_TMP_I64 + 1));
                    sink.add_instr(Instruction::I64Const(i32::MAX.into()));
                    sink.add_instr(Instruction::I64GtS);
                    sink.add_instr(Instruction::I32Or);
                    Ok(())
                })
            }),
            (8, 8) | (16, 16) => return Err(InstructionError::UnimplementedInstruction),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    pub fn emit_int_signed_borrow(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        match (a.size(), b.size()) {
            // with i32 then just use i64
            (4, 4) => self.emit_store(out, false, |sink| {
                sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                    sink.emit_value(a)?;
                    sink.add_instr(Instruction::I64ExtendI32S);
                    sink.emit_value(b)?;
                    sink.add_instr(Instruction::I64ExtendI32S);
                    sink.add_instr(Instruction::I64Sub);
                    sink.add_instr(Instruction::LocalTee(LOCAL_TMP_I64 + 1));
                    sink.add_instr(Instruction::I64Const(i32::MIN.into()));
                    sink.add_instr(Instruction::I64LtS);
                    sink.add_instr(Instruction::LocalGet(LOCAL_TMP_I64 + 1));
                    sink.add_instr(Instruction::I64Const(i32::MAX.into()));
                    sink.add_instr(Instruction::I64GtS);
                    sink.add_instr(Instruction::I32Or);
                    Ok(())
                })
            }),
            (8, 8) | (16, 16) => return Err(InstructionError::UnimplementedInstruction),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    pub fn emit_bit_negation(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        match (a.size(), out.size) {
            (1, 1) | (2, 2) | (4, 4) => self.emit_store(out, false, |sink| {
                sink.emit_value(a)?;
                match a.size() {
                    1 => sink
                        .instructions
                        .push(Instruction::I32Const(u8::MAX.into())),
                    2 => sink
                        .instructions
                        .push(Instruction::I32Const(u16::MAX.into())),
                    4 => sink
                        .instructions
                        .push(Instruction::I32Const(u32::MAX as i32)),
                    _ => return Err(InstructionError::InvalidValueSize),
                }
                sink.add_instr(Instruction::I32Xor);
                Ok(())
            }),
            (8, 8) => self.emit_store(out, false, |sink| {
                sink.emit_value(a)?;
                sink.add_instr(Instruction::I64Const(u64::MAX as i64));
                sink.add_instr(Instruction::I64Xor);
                Ok(())
            }),
            (16, 16) => self.emit_store(out, false, |sink| {
                sink.emit_value(a)?;
                sink.add_instr(Instruction::V128Const(u128::MAX as i128));
                sink.add_instr(Instruction::V128Xor);
                Ok(())
            }),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    pub fn emit_zero_extend(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        self.emit_store(out, false, |sink| {
            sink.emit_unsigned_resize(a.size().into(), out.size.into(), |sink| sink.emit_value(a))
        })
    }

    pub fn emit_sign_extend(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        self.emit_store(out, false, |sink| {
            sink.emit_signed_resize(a.size().into(), out.size.into(), |sink| sink.emit_value(a))
        })
    }

    pub fn emit_count_ones(
        &mut self,
        _a: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        // TODO
        self.emit_store(out, false, |_sink| {
            Err(InstructionError::UnimplementedInstruction)
        })
    }

    pub fn emit_count_leading_zeroes(
        &mut self,
        _a: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        // TODO
        self.emit_store(out, false, |_sink| {
            Err(InstructionError::UnimplementedInstruction)
        })
    }

    pub fn emit_unsigned_resize(
        &mut self,
        src_len: u32,
        dst_len: u32,
        emit_value: impl FnOnce(&mut CodeEmitionCtx<'_>) -> Result<(), InstructionError>,
    ) -> Result<(), InstructionError> {
        match (src_len, dst_len) {
            // empty size
            (0, _) | (_, 0) => return Err(InstructionError::InvalidValueSize),
            // invalid values
            (3 | 5..=7 | 9..=15 | 17.., _) | (_, 3 | 5..=7 | 9..=15 | 17..) => {
                return Err(InstructionError::InvalidValueSize);
            }

            // if already i32, don't shrink
            (4, 1 | 2) | (2, 1) => {
                emit_value(self)?;
            }
            // wrap i64 into i32
            (8, 1 | 2 | 4) => {
                emit_value(self)?;
                self.add_instr(Instruction::I32WrapI64);
            }
            (16, 1 | 2 | 4) => {
                emit_value(self)?;
                match dst_len {
                    1 => self.add_instr(Instruction::I8x16ExtractLaneU(0)),
                    2 => self.add_instr(Instruction::I16x8ExtractLaneU(0)),
                    4 => self.add_instr(Instruction::I32x4ExtractLane(0)),
                    _ => unreachable!(),
                };
            }
            (16, 8) => {
                emit_value(self)?;
                self.add_instr(Instruction::I64x2ExtractLane(0));
            }

            // same size
            (1, 1) | (2, 2) | (4, 4) | (8, 8) | (16, 16) => {
                emit_value(self)?;
            }
            // already i32, nothing to do
            (1, 2) | (1 | 2, 4) => {
                emit_value(self)?;
            }
            // extend i32 into i64
            (1 | 2 | 4, 8) => {
                emit_value(self)?;
                self.add_instr(Instruction::I64ExtendI32U);
            }
            // extend i32 into v128
            (1 | 2 | 4, 16) => {
                self.add_instr(Instruction::V128Const(0));
                emit_value(self)?;
                match src_len {
                    1 => self.add_instr(Instruction::I8x16ReplaceLane(0)),
                    2 => self.add_instr(Instruction::I16x8ReplaceLane(0)),
                    4 => self.add_instr(Instruction::I32x4ReplaceLane(0)),
                    _ => unreachable!(),
                };
            }
            (8, 16) => {
                self.add_instr(Instruction::V128Const(0));
                emit_value(self)?;
                self.add_instr(Instruction::I64x2ReplaceLane(0));
            }
        }
        Ok(())
    }

    pub fn emit_signed_resize(
        &mut self,
        src_len: u32,
        dst_len: u32,
        emit_value: impl FnOnce(&mut CodeEmitionCtx) -> Result<(), InstructionError>,
    ) -> Result<(), InstructionError> {
        match (src_len, dst_len) {
            // empty size
            (0, _) | (_, 0) => return Err(InstructionError::InvalidValueSize),
            // invalid values
            (3 | 5..=7 | 9..=15 | 17.., _) | (_, 3 | 5..=7 | 9..=15 | 17..) => {
                return Err(InstructionError::InvalidValueSize);
            }

            // if already i32, don't shrink
            (4, 1 | 2) | (2, 1) => emit_value(self)?,
            // wrap i64 into i32
            (8, 1 | 2 | 4) => {
                emit_value(self)?;
                self.add_instr(Instruction::I32WrapI64);
            }
            (16, 1 | 2 | 4) => {
                emit_value(self)?;
                match dst_len {
                    1 => self.add_instr(Instruction::I8x16ExtractLaneS(0)),
                    2 => self.add_instr(Instruction::I16x8ExtractLaneS(0)),
                    4 => self.add_instr(Instruction::I32x4ExtractLane(0)),
                    _ => return Err(InstructionError::InvalidValueSize),
                };
            }
            (16, 8) => {
                emit_value(self)?;
                self.add_instr(Instruction::I64x2ExtractLane(0));
            }

            // nothing todo
            (1, 1) | (2, 2) | (4, 4) | (8, 8) | (16, 16) => emit_value(self)?,

            // any value < 4 is already i32
            (1, 2 | 4) => {
                emit_value(self)?;
                self.add_instr(Instruction::I32Extend8S);
            }
            (2, 4) => {
                emit_value(self)?;
                self.add_instr(Instruction::I32Extend16S);
            }
            // NOTE I64ExtendI32S/I64Extend32S are diferent
            (1, 8) => {
                emit_value(self)?;
                self.add_instr(Instruction::I64ExtendI32U);
                self.add_instr(Instruction::I64Extend8S);
            }
            (2, 8) => {
                emit_value(self)?;
                self.add_instr(Instruction::I64ExtendI32U);
                self.add_instr(Instruction::I64Extend16S);
            }
            (4, 8) => {
                emit_value(self)?;
                self.add_instr(Instruction::I64ExtendI32S);
            }
            (1 | 2 | 4, 16) => {
                self.add_instr(Instruction::V128Const(u128::MIN as i128));
                self.add_instr(Instruction::V128Const(u128::MAX as i128));
                emit_value(self)?;
                self.add_instr(Instruction::LocalTee(LOCAL_TMP_I32 + 1));
                self.add_instr(Instruction::I32Const(0));
                self.add_instr(Instruction::I64GeS);
                self.add_instr(Instruction::Select);
                self.add_instr(Instruction::LocalGet(LOCAL_TMP_I32 + 1));
                match src_len {
                    1 => self.add_instr(Instruction::I8x16ReplaceLane(0)),
                    2 => self.add_instr(Instruction::I16x8ReplaceLane(0)),
                    4 => self.add_instr(Instruction::I32x4ReplaceLane(0)),
                    _ => return Err(InstructionError::InvalidValueSize),
                };
            }
            (8, 16) => {
                self.add_instr(Instruction::V128Const(u128::MIN as i128));
                self.add_instr(Instruction::V128Const(u128::MAX as i128));
                emit_value(self)?;
                self.add_instr(Instruction::LocalTee(LOCAL_TMP_I64 + 1));
                self.add_instr(Instruction::I64Const(0));
                self.add_instr(Instruction::I64GeS);
                self.add_instr(Instruction::Select);
                self.add_instr(Instruction::LocalGet(LOCAL_TMP_I64 + 1));
                self.add_instr(Instruction::I64x2ReplaceLane(0));
            }
        }
        Ok(())
    }

    /// Emits a value as a float, reinterpreting its integer bits as an f32/f64.
    fn emit_float_value(&mut self, value: pcode::Value) -> Result<(), InstructionError> {
        self.emit_value(value)?;
        match value.size() {
            4 => self.add_instr(Instruction::F32ReinterpretI32),
            8 => self.add_instr(Instruction::F64ReinterpretI64),
            _ => return Err(InstructionError::InvalidValueSize),
        };
        Ok(())
    }

    /// Emits a float binary operation, reinterpreting the result back to integer bits.
    pub fn emit_float_binop(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
    ) -> Result<(), InstructionError> {
        if a.size() != b.size() {
            return Err(InstructionError::InvalidValueSize);
        }
        match a.size() {
            4 => self.emit_store(out, true, |sink| {
                sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                    sink.emit_float_value(a)?;
                    sink.emit_float_value(b)?;
                    sink.add_instr(op32);
                    Ok(())
                })
            }),
            8 => self.emit_store(out, true, |sink| {
                sink.emit_unsigned_resize(8, out.size.into(), |sink| {
                    sink.emit_float_value(a)?;
                    sink.emit_float_value(b)?;
                    sink.add_instr(op64);
                    Ok(())
                })
            }),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    /// Emits a float unary operation, reinterpreting the result back to integer bits.
    pub fn emit_float_uniop(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
    ) -> Result<(), InstructionError> {
        match a.size() {
            4 => self.emit_store(out, true, |sink| {
                sink.emit_unsigned_resize(a.size().into(), out.size.into(), |sink| {
                    sink.emit_float_value(a)?;
                    sink.add_instr(op32);
                    Ok(())
                })
            }),
            8 => self.emit_store(out, true, |sink| {
                sink.emit_unsigned_resize(a.size().into(), out.size.into(), |sink| {
                    sink.emit_float_value(a)?;
                    sink.add_instr(op64);
                    Ok(())
                })
            }),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    /// Emits a float comparison, producing an integer boolean.
    pub fn emit_float_cmp(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
    ) -> Result<(), InstructionError> {
        if a.size() != b.size() {
            return Err(InstructionError::InvalidValueSize);
        }
        match a.size() {
            4 => self.emit_store(out, false, |sink| {
                sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                    sink.emit_float_value(a)?;
                    sink.emit_float_value(b)?;
                    sink.add_instr(op32);
                    Ok(())
                })
            }),
            8 => self.emit_store(out, false, |sink| {
                sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                    sink.emit_float_value(a)?;
                    sink.emit_float_value(b)?;
                    sink.add_instr(op64);
                    Ok(())
                })
            }),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    /// Emits `FloatIsNan`, which is true when the value is unordered with itself.
    pub fn emit_float_is_nan(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        match a.size() {
            4 => self.emit_store(out, false, |sink| {
                sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                    sink.emit_float_value(a)?;
                    sink.emit_float_value(a)?;
                    sink.add_instr(Instruction::F32Ne);
                    Ok(())
                })
            }),
            8 => self.emit_store(out, false, |sink| {
                sink.emit_unsigned_resize(4, out.size.into(), |sink| {
                    sink.emit_float_value(a)?;
                    sink.emit_float_value(a)?;
                    sink.add_instr(Instruction::F64Ne);
                    Ok(())
                })
            }),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    /// Emits an integer-to-float conversion (`IntToFloat`/`UintToFloat`).
    pub fn emit_int_to_float(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
        unsigned: bool,
    ) -> Result<(), InstructionError> {
        match (a.size(), out.size) {
            (4, 4) => self.emit_store(out, true, |sink| {
                sink.emit_value(a)?;
                if unsigned {
                    sink.add_instr(Instruction::F32ConvertI32U);
                } else {
                    sink.add_instr(Instruction::F32ConvertI32S);
                }
                Ok(())
            }),
            (4, 8) => self.emit_store(out, true, |sink| {
                sink.emit_value(a)?;
                if unsigned {
                    sink.add_instr(Instruction::F64ConvertI32U);
                } else {
                    sink.add_instr(Instruction::F64ConvertI32S);
                }
                Ok(())
            }),
            (8, 4) => self.emit_store(out, true, |sink| {
                sink.emit_value(a)?;
                if unsigned {
                    sink.add_instr(Instruction::F32ConvertI64U);
                } else {
                    sink.add_instr(Instruction::F32ConvertI64S);
                }
                Ok(())
            }),
            (8, 8) => self.emit_store(out, true, |sink| {
                sink.emit_value(a)?;
                if unsigned {
                    sink.add_instr(Instruction::F64ConvertI64U);
                } else {
                    sink.add_instr(Instruction::F64ConvertI64S);
                }
                Ok(())
            }),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    /// Emits a float-to-float conversion (`FloatToFloat`).
    pub fn emit_float_to_float(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        match (a.size(), out.size) {
            (4, 4) | (8, 8) => self.emit_store(out, true, |sink| sink.emit_value(a)),
            (4, 8) => self.emit_store(out, true, |sink| {
                sink.emit_float_value(a)?;
                sink.add_instr(Instruction::F64PromoteF32);
                Ok(())
            }),
            (8, 4) => self.emit_store(out, true, |sink| {
                sink.emit_float_value(a)?;
                sink.add_instr(Instruction::F32DemoteF64);
                Ok(())
            }),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    /// Emits a float-to-int conversion (`FloatToInt`), saturating like the interpreter.
    pub fn emit_float_to_int(
        &mut self,
        a: pcode::Value,
        out: pcode::VarNode,
    ) -> Result<(), InstructionError> {
        match (a.size(), out.size) {
            (4, 1 | 2 | 4) => self.emit_store(out, false, |sink| {
                sink.emit_float_value(a)?;
                sink.add_instr(Instruction::I32TruncSatF32S);
                Ok(())
            }),
            (4, 8) => self.emit_store(out, false, |sink| {
                sink.emit_float_value(a)?;
                sink.add_instr(Instruction::I64TruncSatF32S);
                Ok(())
            }),
            (8, 1 | 2 | 4) => self.emit_store(out, false, |sink| {
                sink.emit_float_value(a)?;
                sink.add_instr(Instruction::I32TruncSatF64S);
                Ok(())
            }),
            (8, 8) => self.emit_store(out, false, |sink| {
                sink.emit_float_value(a)?;
                sink.add_instr(Instruction::I64TruncSatF64S);
                Ok(())
            }),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    /// Emits a shift operation, handling p-code's oversized-shift semantics.
    ///
    /// P-code does not mask the shift amount: a shift by more than the width of the value produces
    /// zero for logical shifts and the sign fill for arithmetic right shifts. Wasm masks the shift
    /// amount, so the oversized case is handled explicitly.
    pub fn emit_shift(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
        signed: bool,
        overflow_zero: bool,
    ) -> Result<(), InstructionError> {
        let target_size: u32 = match out.size {
            1 | 2 | 4 => 4,
            8 => 8,
            16 => return Err(InstructionError::UnimplementedInstruction),
            _ => return Err(InstructionError::InvalidValueSize),
        };
        let is_i64 = target_size == 8;
        let max_shift = (out.size as u32 * 8) - 1;

        self.emit_store(out, false, |sink| {
            sink.emit_unsigned_resize(target_size, out.size.into(), |sink| {
                // Check whether the shift amount exceeds the width of the value.
                sink.emit_unsigned_resize(b.size().into(), target_size, |sink| sink.emit_value(b))?;
                if is_i64 {
                    sink.add_instr(Instruction::I64Const(max_shift as i64));
                    sink.add_instr(Instruction::I64GtU);
                } else {
                    sink.add_instr(Instruction::I32Const(max_shift as i32));
                    sink.add_instr(Instruction::I32GtU);
                }

                let result_type = if is_i64 { ValType::I64 } else { ValType::I32 };
                sink.add_instr(Instruction::If(BlockType::Result(result_type)));

                // Oversized shift: zero for logical shifts, sign fill for arithmetic shifts.
                if overflow_zero {
                    if is_i64 {
                        sink.add_instr(Instruction::I64Const(0));
                    } else {
                        sink.add_instr(Instruction::I32Const(0));
                    }
                } else {
                    sink.emit_signed_resize(a.size().into(), target_size, |sink| {
                        sink.emit_value(a)
                    })?;
                    if is_i64 {
                        sink.add_instr(Instruction::I64Const(max_shift as i64));
                        sink.add_instr(Instruction::I64ShrS);
                    } else {
                        sink.add_instr(Instruction::I32Const(max_shift as i32));
                        sink.add_instr(Instruction::I32ShrS);
                    }
                }

                sink.add_instr(Instruction::Else);
                if signed {
                    sink.emit_signed_resize(a.size().into(), target_size, |sink| {
                        sink.emit_value(a)
                    })?;
                } else {
                    sink.emit_unsigned_resize(a.size().into(), target_size, |sink| {
                        sink.emit_value(a)
                    })?;
                };
                sink.emit_unsigned_resize(b.size().into(), target_size, |sink| sink.emit_value(b))?;
                if is_i64 {
                    sink.add_instr(op64);
                } else {
                    sink.add_instr(op32);
                }
                sink.add_instr(Instruction::End);
                Ok(())
            })
        })
    }

    /// Emits a rotate operation. Only 4- and 8-byte values are supported, since wasm's rotate
    /// instructions operate on the full i32/i64 width.
    pub fn emit_rotate(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        op32: Instruction<'static>,
        op64: Instruction<'static>,
    ) -> Result<(), InstructionError> {
        if a.size() != out.size {
            return Err(InstructionError::InvalidValueSize);
        }
        match a.size() {
            4 => self.emit_store(out, false, |sink| {
                sink.emit_value(a)?;
                sink.emit_unsigned_resize(b.size().into(), 4, |sink| sink.emit_value(b))?;
                sink.add_instr(op32);
                Ok(())
            }),
            8 => self.emit_store(out, false, |sink| {
                sink.emit_value(a)?;
                sink.emit_unsigned_resize(b.size().into(), 8, |sink| sink.emit_value(b))?;
                sink.add_instr(op64);
                Ok(())
            }),
            16 => Err(InstructionError::UnimplementedInstruction),
            _ => Err(InstructionError::InvalidValueSize),
        }
    }

    /// Emits a `Select` operation, choosing `a` when the condition is non-zero and `b` otherwise.
    pub fn emit_select(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        cond_var: pcode::VarId,
    ) -> Result<(), InstructionError> {
        if a.size() != b.size() {
            return Err(InstructionError::InvalidValueSize);
        }
        let cond = pcode::VarNode::new(cond_var, 1);
        self.emit_store(out, false, |sink| {
            sink.emit_unsigned_resize(a.size().into(), out.size.into(), |sink| {
                sink.emit_value(a)?;
                sink.emit_value(b)?;
                sink.emit_load(cond)?;
                sink.add_instr(Instruction::Select);
                Ok(())
            })
        })
    }

    /// Emits a division or remainder operation, trapping like the interpreter on divide-by-zero
    /// (and on signed overflow for signed operations).
    pub fn emit_div(
        &mut self,
        a: pcode::Value,
        b: pcode::Value,
        out: pcode::VarNode,
        signed: bool,
        is_rem: bool,
        current_addr: u64,
    ) -> Result<(), InstructionError> {
        if a.size() != b.size() || a.size() != out.size {
            return Err(InstructionError::InvalidValueSize);
        }
        let is_i64 = match a.size() {
            4 => false,
            8 => true,
            16 => return Err(InstructionError::UnimplementedInstruction),
            _ => return Err(InstructionError::InvalidValueSize),
        };

        // Check for division by zero (and signed overflow).
        self.emit_value(b)?;
        if is_i64 {
            self.add_instr(Instruction::I64Eqz);
        } else {
            self.add_instr(Instruction::I32Eqz);
        }
        if signed {
            // Also trap when `a == INT_MIN && b == -1`.
            self.emit_value(a)?;
            if is_i64 {
                self.add_instr(Instruction::I64Const(i64::MIN));
                self.add_instr(Instruction::I64Eq);
            } else {
                self.add_instr(Instruction::I32Const(i32::MIN));
                self.add_instr(Instruction::I32Eq);
            }
            self.emit_value(b)?;
            if is_i64 {
                self.add_instr(Instruction::I64Const(-1));
                self.add_instr(Instruction::I64Eq);
            } else {
                self.add_instr(Instruction::I32Const(-1));
                self.add_instr(Instruction::I32Eq);
            }
            self.add_instr(Instruction::I32And);
            self.add_instr(Instruction::I32Or);
        }

        self.add_instr(Instruction::If(BlockType::Empty));
        self.emit_exception_write_const(ExceptionCode::DivisionException, current_addr);
        self.add_instr(Instruction::I64Const(current_addr as i64));
        self.add_instr(Instruction::Return);
        self.add_instr(Instruction::End);

        self.emit_store(out, false, |sink| {
            sink.emit_value(a)?;
            sink.emit_value(b)?;
            match (is_i64, signed, is_rem) {
                (false, false, false) => sink.add_instr(Instruction::I32DivU),
                (false, true, false) => sink.add_instr(Instruction::I32DivS),
                (false, false, true) => sink.add_instr(Instruction::I32RemU),
                (false, true, true) => sink.add_instr(Instruction::I32RemS),
                (true, false, false) => sink.add_instr(Instruction::I64DivU),
                (true, true, false) => sink.add_instr(Instruction::I64DivS),
                (true, false, true) => sink.add_instr(Instruction::I64RemU),
                (true, true, true) => sink.add_instr(Instruction::I64RemS),
            }
            Ok(())
        })
    }
}
