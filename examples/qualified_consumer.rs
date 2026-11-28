//! Standalone engineering-project workflow using test-only owner codecs.

#[cfg(feature = "native")]
#[path = "qualified_consumer/workflow.rs"]
mod workflow;

#[cfg(feature = "native")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args_os()
        .nth(1)
        .ok_or("supply a new directory for qualification artifacts")?;
    workflow::run(std::path::Path::new(&output))?;
    println!("PASS Project Manager standalone workflow");
    Ok(())
}

#[cfg(not(feature = "native"))]
fn main() {
    eprintln!("Enable the native feature for the qualification example.");
}
