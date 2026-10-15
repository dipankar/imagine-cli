use crate::errors::{ImagineError, Result};
use crate::output;

pub fn run() -> Result<()> {
    let skill_content = include_str!("../../.claude/skills/imagine/SKILL.md");
    let home = dirs::home_dir()
        .ok_or_else(|| ImagineError::Config("Cannot find home directory".into()))?;
    let skill_dir = home.join(".claude").join("skills").join("imagine");
    std::fs::create_dir_all(&skill_dir)?;
    let skill_path = skill_dir.join("SKILL.md");
    std::fs::write(&skill_path, skill_content)?;
    output::print_json(&serde_json::json!({
        "status": "ok",
        "path": skill_path.to_string_lossy(),
        "message": "Skill installed. Restart Claude Code to activate."
    }));
    Ok(())
}
