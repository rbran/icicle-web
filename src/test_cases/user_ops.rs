use icicle_cpu::{Cpu, ExceptionCode};
use pcode::{Value, VarNode};

pub fn nop_user_op(_cpu: &mut Cpu, _dst: VarNode, _values: [Value; 2]) {}

pub fn halt_exec(cpu: &mut Cpu, dst: VarNode, _values: [Value; 2]) {
    // TODO check imm and put it in value?
    cpu.exception = icicle_cpu::Exception {
        code: ExceptionCode::Halt as u32,
        value: 0,
    };
    cpu.write_reg(dst, cpu.read_pc());
}

// RiscV userops:
// trap
// ebreak
// ecall
// fence
// fence.i
// wfi
// sfence.vm
// sfence.vma
// custom0
// custom0.rs1
// custom0.rs1.rs2
// custom0.rd
// custom0.rd.rs1
// custom0.rd.rs1.rs2
// custom1
// custom1.rs1
// custom1.rs1.rs2
// custom1.rd
// custom1.rd.rs1
// custom1.rd.rs1.rs2
// custom2
// custom2.rs1
// custom2.rs1.rs2
// custom2.rd
// custom2.rd.rs1
// custom2.rd.rs1.rs2
// custom3
// custom3.rs1
// custom3.rs1.rs2
// custom3.rd
// custom3.rd.rs1
// custom3.rd.rs1.rs2"
