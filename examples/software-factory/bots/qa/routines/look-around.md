---
cron: 0 */4 * * *
mode: look_around
---
Routine patrol. Check that `main` of each repository in /shared/repos still builds and its tests pass. Also inspect /workspace (git status, recent changes, failing builds or tests, TODOs). For each concrete problem or improvement worth a human's attention, call `suggest` once.
