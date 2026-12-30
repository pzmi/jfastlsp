# 0050. The gate runs on GitHub before main moves

Date: 2026-12-29

## Status

Accepted (owner, 2026-12-29). Supersedes [0002](0002-integrate-on-main-one-signed-off-commit-per-task.md).

## Context

ADR 0002 has every commit gated on the orchestrator's machine and pushed to `main` when that is green; CI then confirms
it. By the end of 2026 that local gate took about 25 minutes, one landing at a time, on the machine that the lanes build
on. GitHub ran the same checks again after the push, and more of them (arm64, mounts, Gradle, the benchmarks, CodeQL), in
about nine minutes on machines of their own. So what decided was the slower and smaller of the two, and a fault that only
GitHub could see was found on `main`.

The owner, 2026-12-29: "It seems like testing and verification takes a lot of time. Can we speed it up somehow?" and, asked
whether GitHub's checks may run first: "Yes, run the full checks on GitHub first".

## Decision

- **`main` moves only to a commit that GitHub's checks have passed.** The merged commit is pushed to a branch of its own.
  When CI, the benchmarks and CodeQL are green on that very commit, `main` is moved to it by a fast-forward.
- **The orchestrator's machine keeps the whole gate** as the way to land when GitHub's checks cannot run.
- **From ADR 0002 stays:** integration directly on `main`, one signed-off commit per task, reviewed before it lands and
  landed by the orchestrator alone; no pull-request flow, no force-push, a linear history.

## Consequences

- Gained: GitHub's runs take about nine minutes (measured side by side on two commits of that day) where the local gate
  took about 25, and leave the machine to the lanes; arm64, a slower
  product and a less useful one are found before `main` has them; the build that decides is a clean one.
- Lost: a commit is public before it has passed anything but the landing's own first checks, so its secrets are looked for
  before that push. Landing depends on GitHub and its runners. The gate no longer runs as root for each commit.
- A candidate is judged by the workflow files that it brings. What must have run is therefore held by the checkout that
  lands, a change of what judges needs a word of the orchestrator's after its review, and a job that is there and does nothing
  is found by the architecture test and by review only.

## Alternatives considered

- **GitHub's merge queue:** it needs a repository of an organisation (ADR 0030), and pull requests.
- **A pull request per task:** the same runs, and an action of someone's for each task (ADR 0002).
- **A faster local gate alone:** worth doing for the lanes, and still without arm64, the benchmarks' runner class or CodeQL.
