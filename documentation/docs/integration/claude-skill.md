# Claude Skill

`imagine` can install itself as a [Claude Code skill](https://docs.anthropic.com/en/docs/claude-code), teaching Claude how to use the CLI effectively without needing an MCP server.

## Install the Skill

```bash
imagine install-skill
```

This copies the skill file to `~/.claude/skills/imagine/SKILL.md` and outputs:

```json
{
  "status": "ok",
  "path": "/home/user/.claude/skills/imagine/SKILL.md",
  "message": "Skill installed. Restart Claude Code to activate."
}
```

!!! note
    Restart Claude Code after installing the skill for it to take effect.

## What the Skill Teaches Claude

The installed skill provides Claude with:

- **Setup verification** -- How to check if `imagine` is configured (`imagine credits`)
- **Command reference** -- All available commands and their flags
- **Recommended workflows** -- Step-by-step sequences for generation, editing, and analysis
- **Model selection guide** -- Which models to use for different use cases (quality, speed, cost, editing, text rendering)
- **Prompt tips** -- How to write effective image generation prompts
- **Output parsing** -- How to interpret JSON output and handle errors
- **Error recovery** -- What each error code means and how to fix it

## How to Use It

After installing the skill and restarting Claude Code, Claude will automatically use `imagine` when you ask it to:

- Generate images
- Edit or modify photos
- Describe or analyze images
- Work with AI image models

**Example conversation:**

> "Generate a logo for my coffee shop called 'Bean There'"

Claude will:

1. Check credits with `imagine credits`
2. List available models with `imagine models list --sort price`
3. Estimate cost with `imagine cost`
4. Generate the image with `imagine generate`
5. Report the result with the output path and cost

## Skill vs MCP

| Feature | Skill | MCP |
|---------|-------|-----|
| Setup complexity | One command | Config file editing |
| Works in Claude Code | Yes | Yes |
| Works in Claude Desktop | No | Yes |
| Auto-discovery of tools | Via skill file | Via MCP protocol |
| Requires running server | No | Yes (stdio) |

!!! tip
    For Claude Code, the skill approach is simpler. For Claude Desktop or other MCP-compatible clients, use the [MCP server](mcp.md).
