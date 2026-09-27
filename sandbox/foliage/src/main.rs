mod harness;
mod scene;
mod techniques;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    env_logger::builder().filter_level(log::LevelFilter::Info).try_init()?;
    if let Some(technique) = techniques::TechniqueKind::parse(std::env::args().skip(1))? {
        harness::run(technique)?;
    }
    Ok(())
}
