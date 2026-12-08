---
name: release-checklist
description: Pre-release verification workflow covering tests, formatting, changelog, and security review. Use before tagging or publishing any release.
---

# Release Checklist

1. Confirm working tree has no unintended diffs or leftover debug logs.
2. Run the project's full test suite and linter; record exact pass counts.
3. Verify version numbers and release notes match the target tag.
4. Confirm no secrets, tokens, or local paths are staged in tracked files.
