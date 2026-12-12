use sigmaos_package_manager::backend::MemoryBackend;
use sigmaos_package_manager::engine::{ExecOutcome, TransactionEngine};
use sigmaos_package_manager::transaction::{Op, Transaction};

#[test]
fn transaction_engine_applies_operations_through_backend_interface() {
    // Arrange
    let mut backend = MemoryBackend::new();
    let mut transaction = Transaction::new(vec![
        Op::Install("base-runtime".into()),
        Op::Install("editor".into()),
    ]);

    // Act
    let outcome = TransactionEngine::new(&mut backend).execute(&mut transaction);

    // Assert
    assert_eq!(outcome, ExecOutcome::Committed);
    assert_eq!(backend.packages["base-runtime"], "installed");
    assert_eq!(backend.packages["editor"], "installed");
}
