mod toml;
use anyhow::Result;
use toml::Toml;
fn main() -> Result<()> {
    let toml = Toml::new("path to any toml file".to_string())?;

    println!("Crates summary (declared -> resolved):");
    for c in toml.crates {
        println!(
            "- {:<20} declared: {:<12} resolved: {:<12} direct: {:<12}   {:<12} ({})",
            c.name,
            c.declared_version.unwrap_or_else(|| "-".into()),
            c.resolved_version.unwrap_or_else(|| "-".into()),
            c.direct,
            c.dependency_type,
            c.path
        );
    }

    Ok(())
}
