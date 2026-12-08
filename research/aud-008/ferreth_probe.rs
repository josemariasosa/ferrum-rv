use alloy_primitives::U256;
use ferreth_compiler::{
    orchestrator::execute_guest_evm_bytecode,
    rv64::{
        executor::{ExecutorError, IntegerRegister, Rv64Executor, RvemuExecutor},
        guest::GuestExecutionStatus,
    },
};

const ENTRY_PC: u64 = RvemuExecutor::DRAM_BASE;
const EXIT_PC: u64 = ENTRY_PC + 0x1000;

const LBU_X6_0_X5: u32 = 0x0002_c303;
const LD_X6_0_X5: u32 = 0x0002_b303;
const SD_X6_0_X5: u32 = 0x0062_b023;
const SB_X6_0_X5: u32 = 0x0062_8023;
const JAL_X0_PLUS_4: u32 = 0x0040_006f;

fn register(index: u8) -> IntegerRegister {
    IntegerRegister::new(index).expect("valid register")
}

fn executor_with_instruction(instruction: u32) -> RvemuExecutor {
    let mut executor = RvemuExecutor::new().expect("construct native executor");
    executor
        .load_code(&instruction.to_le_bytes())
        .expect("load witness instruction");
    executor
}

fn assert_execution_fault(
    result: Result<ferreth_compiler::rv64::executor::ExecutionReport, ExecutorError>,
    expected_description: &str,
    expected_executed: u64,
) {
    match result {
        Err(ExecutorError::ExecutionFault {
            executed_instructions,
            description,
        }) => {
            assert_eq!(executed_instructions, expected_executed);
            assert_eq!(description, expected_description);
        }
        other => panic!("expected {expected_description} execution fault, got {other:?}"),
    }
}

#[test]
fn load_at_exclusive_end_is_a_host_facing_fault() {
    let mut executor = executor_with_instruction(LBU_X6_0_X5);
    executor.write_register(register(5), RvemuExecutor::DRAM_END);

    assert_execution_fault(executor.execute(ENTRY_PC, EXIT_PC, 4), "LoadAccessFault", 0);
}

#[test]
fn load_crossing_exclusive_end_is_a_host_facing_fault() {
    let mut executor = executor_with_instruction(LD_X6_0_X5);
    executor.write_register(register(5), RvemuExecutor::DRAM_END - 4);

    assert_execution_fault(executor.execute(ENTRY_PC, EXIT_PC, 4), "LoadAccessFault", 0);
}

#[test]
fn store_at_exclusive_end_is_a_host_facing_fault() {
    let mut executor = executor_with_instruction(SB_X6_0_X5);
    executor.write_register(register(5), RvemuExecutor::DRAM_END);
    executor.write_register(register(6), 0xa5);

    assert_execution_fault(
        executor.execute(ENTRY_PC, EXIT_PC, 4),
        "StoreAMOAccessFault",
        0,
    );
}

#[test]
fn crossing_store_is_a_host_facing_fault_without_partial_write() {
    let mut executor = executor_with_instruction(SD_X6_0_X5);
    let address = RvemuExecutor::DRAM_END - 4;
    let original = [0x04, 0x03, 0x02, 0x01];
    executor
        .write_memory(address, &original)
        .expect("initialize final in-range word");
    executor.write_register(register(5), address);
    executor.write_register(register(6), 0x8877_6655_4433_2211);

    assert_execution_fault(
        executor.execute(ENTRY_PC, EXIT_PC, 4),
        "StoreAMOAccessFault",
        0,
    );

    let mut after = [0; 4];
    executor
        .read_memory(address, &mut after)
        .expect("read final in-range word");
    assert_eq!(after, original);
}

#[test]
fn fetch_at_exclusive_end_is_a_host_facing_fault() {
    let mut executor = RvemuExecutor::new().expect("construct native executor");
    let entry = RvemuExecutor::DRAM_END - 4;
    executor
        .write_memory(entry, &JAL_X0_PLUS_4.to_le_bytes())
        .expect("write last in-range jump");

    assert_execution_fault(
        executor.execute(entry, EXIT_PC, 2),
        "InstructionAccessFault",
        1,
    );
}

#[test]
fn canonical_verified_guest_publishes_expected_result() {
    let result =
        execute_guest_evm_bytecode(&[0x60, 0x2a, 0x00], 3).expect("execute verified guest");

    assert_eq!(result.guest_result().status(), GuestExecutionStatus::Normal);
    assert_eq!(result.guest_result().stack(), &[U256::from(42)]);
    assert_eq!(result.guest_result().gas_used(), 3);
    assert_eq!(result.instruction_metrics().total(), 27);
}

#[test]
fn canonical_push32_emits_only_legal_slli_encodings() {
    let mut bytecode = vec![0x7f];
    bytecode.extend(0u8..32);
    bytecode.push(0x00);
    let result = execute_guest_evm_bytecode(&bytecode, 3).expect("execute verified PUSH32");
    let image = result.machine_code();
    assert_eq!(image.len() % 4, 0);

    let mut shift_count = 0;
    for bytes in image.chunks_exact(4) {
        let word = u32::from_le_bytes(bytes.try_into().expect("four-byte instruction"));
        if word & 0x7f == 0x13 && (word >> 12) & 0x7 == 0b001 {
            shift_count += 1;
            assert_eq!(word >> 26, 0, "reserved SLLI funct6 in {word:#010x}");
        }
    }
    assert!(shift_count > 0, "PUSH32 should emit SLLI instructions");
}
