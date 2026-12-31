//! The core server: Layers 1, 1b, 2, 3, 4 and 5. See the library's docs for
//! why there are two binaries.

fn main() -> anyhow::Result<()> {
    witness_marks::serve(&witness_marks::core_registry())
}
