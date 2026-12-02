---
name: shared-repo
description: How to create, clone, branch and push the factory's shared git repositories under /shared/repos
---

# Shared repositories

Every project is a bare repository at `/shared/repos/<project>.git`. All bots share the group that owns `/shared`, so the repository must be group-writable.

## Create a project (architect only, once)

```sh
git init --bare --shared=group -b main /shared/repos/<project>.git
git clone /shared/repos/<project>.git /workspace/<project>
cd /workspace/<project>
# add README.md, .gitignore, build/test entry points
git add -A && git commit -m "Initial skeleton" && git push origin main
```

## Start work on a task

```sh
git config --global user.name "<your bot_id>"
git config --global user.email "<your bot_id>@botness.local"
[ -d /workspace/<project> ] || git clone /shared/repos/<project>.git /workspace/<project>
cd /workspace/<project>
git fetch origin && git switch main && git pull --ff-only
git switch -c <role>/<slug>        # or: git switch <role>/<slug> && git pull --ff-only
```

## Finish

```sh
<run the tests>
git push -u origin <role>/<slug>
git log --oneline origin/main..HEAD   # put this list in SUMMARY.md
```

## Read someone else's branch

```sh
git fetch origin
git diff origin/main...origin/<role>/<slug>
git switch --detach origin/<role>/<slug>   # to run it
```

If `git push` fails with a permission error, report it as BLOCKED; do not chmod the repository.
