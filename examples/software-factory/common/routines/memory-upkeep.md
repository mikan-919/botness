---
cron: 0 23 * * *
mode: memory_upkeep
only_on_active_days: true
---
Nightly memory upkeep. Review today's timeline with search_history / read_history, check facts against files and `git log` (read-only bash), then rewrite MEMORY.md with update_memory: keep durable, verified facts (project layout, conventions, decisions, open threads), drop stale or wrong ones, merge duplicates. Never delete more than half of the existing text.
