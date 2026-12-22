# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

No version has been tagged yet. The current state of the project:

### Added

- `imagine` CLI to generate, edit and analyze images with any OpenRouter image or vision model; model lists are fetched live.
- Provider abstraction with OpenRouter and local Ollama providers (Ollama for image analysis).
- MCP server exposing provider choice, routing, structured output and account information, plus a Claude Code skill.
- JSON output by default, structured errors, documented error and exit codes, and `--dry-run`.
- Cost estimation before generating, and a local ledger of the billed cost of every call (`imagine cost`, `imagine history`).
- Retries for transient API errors.
- Install script that builds from source.

### Security

- Upgraded rmcp to 2.x, and updated rustls, rustls-webpki and openssl for security advisories.

[Unreleased]: https://github.com/dipankar/imagine-cli/commits/main
