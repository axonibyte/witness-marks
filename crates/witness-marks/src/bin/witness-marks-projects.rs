//! The projects server: Layer P, the write side under the boundary. See the
//! library's docs for why there are three binaries.

fn main() -> anyhow::Result<()> {
    witness_marks::serve(&witness_marks::projects_registry())
}
