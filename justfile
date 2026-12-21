# All project tasks. CI calls these same recipes (PROCESS §7).

# List the recipes
default:
    @just --list

# Run every gate CI runs
check: docs-lint

# Lint Markdown, including relative links and #anchors
docs-lint:
    rumdl check .
