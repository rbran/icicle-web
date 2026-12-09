use std::path::Path;

fn main() {
    let path = Path::new("/home/rbran/src/icicle-web/tests/cases/qemu/riscv64/test-aes/case.yaml");
    let data = std::fs::read_to_string(path).unwrap();
    let case = serde_yaml::from_str(&data).unwrap();
    let mut vm = icicle_web::test_cases::build_vm_for_test(&case).unwrap();

    let vm_exit = icicle_web::test_cases::run_single_case(
        &mut vm,
        path.parent().unwrap(),
        &case,
        &case.runs[0],
        false,
    );

    //let _dis = vm.lift(0x8048018).unwrap();
    let dis = vm.get_disasm(0x8048018).unwrap();
    println!("dis: {dis:?}");

    let a0_var = vm.cpu.arch.sleigh.get_varnode("a0").unwrap();
    let gp_var = vm.cpu.arch.sleigh.get_varnode("gp").unwrap();
    let pc = vm.cpu.read_pc();
    let a0 = vm.cpu.read_reg(a0_var);
    let gp = vm.cpu.read_reg(gp_var);
    println!("vm exit {vm_exit:?}, at {pc:#08x}, a0: {a0}, gp: {gp}");
}
