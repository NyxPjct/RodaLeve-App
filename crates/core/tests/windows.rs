//! O que só existe no Windows de verdade.
#![cfg(windows)]

use rodaleve_core::hardware;

#[test]
fn describes_this_pc() {
    let pc = hardware::detect().unwrap();
    println!("{pc:?}");
    assert!(pc.ram_mb > 256);
    assert!(pc.threads > 0);
    assert!(!pc.cpu.is_empty());
}
