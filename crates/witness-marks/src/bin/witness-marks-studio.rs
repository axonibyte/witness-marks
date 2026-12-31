//! The studio server: Layer V, and Layers E and W when they are built. See
//! the library's docs for why there are two binaries.

fn main() -> anyhow::Result<()> {
    witness_marks::serve(&witness_marks::studio_registry())
}
