---
name: review-checklist
description: What to check in a code review and how to write findings
---

# Review checklist

Run these first:

```sh
cd /workspace/<project> && git fetch origin
git log --oneline origin/main..origin/<branch>
git diff --stat origin/main...origin/<branch>
git diff origin/main...origin/<branch>
```

Check, in order:

1. **Matches the spec and design**: every acceptance criterion has code behind it; interfaces match the published facts.
2. **Correctness**: edge cases, error paths, off-by-one, concurrency, resource cleanup.
3. **Tests**: new logic has tests that would fail without the change. Run them.
4. **Security**: input validation at trust boundaries, no secrets, no shell or SQL built from user input, safe file paths.
5. **Interfaces**: backward compatibility, versioning, clear errors.
6. **Simplicity**: no unused code, no speculative abstraction, no new dependency without a reason.
7. **Readability**: names, structure, comments where the why is not obvious.

Finding format:

```
3. [blocking] src/api/users.rs:88 — empty email passes validation and is stored.
   Reject empty and whitespace-only emails and add a test.
```
