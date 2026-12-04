use icicle_cpu::Cpu;
use pcode::{Value, VarNode};

pub fn nop_user_op(_cpu: &mut Cpu, _var: VarNode, _values: [Value; 2]) {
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
