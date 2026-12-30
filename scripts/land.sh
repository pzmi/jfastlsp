#!/usr/bin/env bash
# Land reviewed commits on origin/main (FND-03, FND-23, ADR 0050, fnd §10.2). The orchestrator's
# one way to integrate: each commit is cherry-pickable, gated on the MERGED tree, and pushed to
# main only on green. Nothing in the calling checkout moves until that push has succeeded.
#
# The gate runs on GitHub before main moves (FND-23, ADR 0050): the merged commit goes to the
# branch candidate/<n>, and main moves to that same commit once CI, Benchmarks and
# CodeQL are green on it. `--local` runs the whole gate here instead, for when Actions is down.
#
# Usage: scripts/land.sh [--local] [--no-push] [--allow-unsigned] [--allow-gate-change]
#                        [--author "Name <email>"] [--remote NAME] [--branch NAME]
#                        [--repo OWNER/NAME] [--limit SECONDS] SHA...
#
#   1. refuse a dirty checkout (modified, staged or untracked files), fetch the remote;
#   2. make a temporary worktree at <remote>/<branch>, cherry-pick each SHA in order, keeping its
#      author, message and trailers (the committer, and the signature, are the environment's);
#   3. resolve only two conflicts: Cargo.lock (take the integration side, then `cargo update -w`)
#      and doc/adr/README.md (union of both sides' rows, sorted); any other conflict aborts and
#      names its files. The index is resolved only when every conflicting line is an index row
#      (prose in the README that both sides changed aborts), and the resulting Cargo.lock diff
#      against the lane's own is printed;
#   4. check the merged commits: each is authored by the owner identity of ADR 0003 (--author
#      overrides it, for a scratch repository), a `Signed-off-by` matching the author
#      (scripts/dco-check.sh) and a signature in the commit HEADER (a `gpgsig` line in the message
#      body does not count; --allow-unsigned waives it for a repository that does not sign);
#   5. check each cherry-picked tree's tool configuration with THIS checkout's xtask
#      (`scripts/xtask.sh tool-config`, built from this checkout, from outside the tree, into
#      a target directory of its own that no gate is given: `$XDG_CACHE_HOME/jfastlsp/land-xtask`,
#      else `~/.cache/jfastlsp/land-xtask`, refused as CARGO_TARGET_DIR; XT-02) before
#      anything there runs, a Cargo.lock resolution included
#      (mise runs code from a trusted configuration as it loads it, `just` evaluates the
#      justfile's `mise bin-paths`, and any cargo command runs a configured rustc-wrapper or a
#      toolchain `path`), never trusting the tree for mise (FND-09); a commit that widens that
#      check's allowlists lands only once this checkout has it (land it by hand, doc/sdlc.md);
#      name every file that the commits change and that may be part of what judges them, and refuse
#      them without --allow-gate-change, which says that a review read this as a change of what
#      judges: a candidate runs its own workflow files, recipes and scripts. What passes without it is
#      a short list (PRODUCT below), so a new kind of file is named. The tests below crates/ are on
#      that list and can be weakened as well: only review sees that;
#   6. scan the repository for secrets with THIS checkout's script (a candidate branch is public
#      before any job of its own has scanned it), push the merged commit to candidate/<n> and
#      ask GitHub every 30 seconds, for --limit seconds (3600), what its runs say: `xtask candidate verdict`,
#      again from THIS checkout, holds the workflows and jobs that must have succeeded, by commit
#      id. What it cannot see is a job of the right name whose steps do nothing: ARCH-ci-lockstep
#      and review hold those. On red, on the limit and on an interrupt main stays where it is, the
#      log of each failed job is kept under `$XDG_CACHE_HOME/jfastlsp/land-logs` (else
#      `~/.cache/...`), and the runs that are not over are cancelled. It never runs a job
#      again. No branch is ever deleted or forced, for the token here may not: <n> is the first whose tip
#      the new commit is on top of, so the branch of a candidate that landed serves the next one, and
#      one that did not land stays, named, for the owner to delete on GitHub. A commit that was a
#      candidate before starts no run again and is refused; each try makes a new one;
#      or, with --local, run `just check` on the merged tree. That gate is not a sandbox: it
#      compiles and runs the tree's build scripts, proc-macros and tests with this user's
#      privileges, so review before landing is the control for code (fnd §3.6). A gate that left
#      the tree changed aborts (what was gated must be what is pushed);
# Before any of it, delete the xtask builds of step 5 that no landing uses and that are not among the three used
# last (each is some 150 MB, one for every checkout that ever landed), and refuse to begin with too little free
# disk (GITHUB_FREE and LOCAL_FREE below), saying how much is missing.
#   7. push the same commit to <remote> <branch>, never forced; when <branch> moved meanwhile
#      (seen while waiting, or by the refused push) fetch and redo everything once. A push that was taken though its answer was lost is a landing: the remote is
#      asked. After --local no run has seen the commit, so its workflows are started
#      on <branch>, or the commands printed.
#
# --no-push implies --local and stops after step 6 (a dry run: the gate on what would land). The
# result is kept as refs/land/last; after a push the local branch fast-forwards to it when it can.
# GitHub is reached by git and by `gh api` only, which hold the token; it is never printed or kept. Each
# such call has a deadline, so that --limit is one of real time, and an interrupt is acted on while it hangs.
# CARGO_TARGET_DIR passes through to the gate (a fresh worktree otherwise builds from scratch), never
# to the tree check: code the gate runs can write into its target directory, and cargo relinks no
# binary it considers fresh, so an xtask built there could be one a gated tree left (the XT-01
# review's LOW, XT-02).
# Exit: 0 landed (or dry run green), 1 refused, aborted or gate red, 2 usage.
#
# Pinned by: tools/jfl-architecture/tests/land_scripts.rs (land cases)
set -euo pipefail
# With it gh would print its requests.
unset GH_DEBUG

# The same `just` as the Stop hook (.claude/hooks/stop-gate.sh): the first on PATH, with the
# bootstrap's ~/.local/bin only as the last resort. The justfile runs the stages' tools from their
# install directories and `_preflight` refuses a mise [env], so how just is found does not change
# what the gate sees (fnd §3.6, FND-08); a mise shim of just loads the tree's mise.toml, which
# xtask's tool-config has passed first (FND-09, XT-01).
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) PATH="$PATH:$HOME/.local/bin" ;; esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
remote=origin
branch=main
push=1
local_gate=0
allow_unsigned=0
allow_gate_change=0
repo=""
# Seconds between two looks at a candidate's runs, those that all of them may take, how many looks in a
# row may fail to read an answer, and the seconds that one call over the network may take.
POLL=30
limit=3600
UNREADABLE=10
DEADLINE=120
# The free megabytes a landing begins with: for its worktree and this checkout's xtask, and for a whole gate
# here, whose build directory was 3.3 GB with all tests in it (FND-24).
GITHUB_FREE=1024
LOCAL_FREE=6144
# What a commit may change without being read as a change of what judges it: the product with its tests and
# data, the plugin that is shipped (nothing of it is run here), and prose. Not prose is required-checks.md, which
# holds the jobs. Every other path is named: tools, scripts, recipes, workflows, pins and lock files, manifests,
# build scripts, lint and dependency policy, benchmarks (one is `precision`'s judge), fixtures.lock with each
# golden that moves, and the crates that are not production in this checkout's architecture.toml: conformance is a
# stage's own program. If that list cannot be read, every crate is named.
production="$(sed -n 's/^production = \[\(.*\)\]$/\1/p' "$here/../architecture.toml" | tr -d '" ' | tr ',' '|')"
PRODUCT="^(crates/(${production:-none})/(src|tests|queries|jdk|gradle)/.+|plugin/.+|doc/.+[.]md)\$"
NOT_PROSE='doc/required-checks.md'
owner="Patryk Żmigrodzki <pzmi@users.noreply.github.com>"
requested=()

die() { echo "land: $*" >&2; exit 1; }

# Refuses to go on when the disk that holds the directory $1 has less than $2 MB free.
room() {
  local free
  free="$(df -Pk "$1" 2>/dev/null | awk 'NR == 2 { print int($4 / 1024) }')"
  [[ "$free" =~ ^[0-9]+$ ]] || die "cannot read how much disk is free for $1"
  [ "$free" -ge "$2" ] ||
    die "the disk of $1 has $free MB free and this landing wants $2: $(($2 - free)) MB are missing; nothing was started"
}

# Deletes the builds of xtask in $land_target/xtask but this checkout's own, the three used last, and any in
# use: one whose lock is held (it is being built) or that runs (its copy in run/ is named after a live process;
# scripts/xtask.sh). Only a directory named as xtask.sh names them, by a SHA-256, never a link. The lock is held
# while it goes, so an xtask.sh that starts just then fails and says so, and builds anew at the next call.
prune_builds() {
  perl -MDigest::SHA=sha256_hex -MFile::Path=remove_tree -MFcntl=:flock -e '
    use strict; use warnings;
    my ($dir, $root) = @ARGV;
    -d $dir or exit 0;
    opendir(my $all, $dir) or die "$dir: $!\n";
    my @builds = grep { /\A[0-9a-f]{64}\z/ && !-l "$dir/$_" && -d _ } readdir $all;
    my $own = sha256_hex($root);
    my %used = map { $_ => ((stat "$dir/$_/run")[9] // 0) } @builds;
    my @old = sort { $used{$b} <=> $used{$a} || $a cmp $b } @builds;
    splice @old, 0, 3;
    for my $name (@old) {
      my $build = "$dir/$name";
      next if $name eq $own;
      open(my $lock, ">>", "$build/lock") or next;
      flock($lock, LOCK_EX | LOCK_NB) or next;
      next if grep { m{/([0-9]+)[.][^/]*\z} && (kill(0, $1) || $!{EPERM}) } glob "\Q$build\E/run/*";
      remove_tree($build, { error => \my $errors });
      print STDERR @$errors ? "land: could not delete all of the old build $build\n" : "land: deleted the old build $build\n";
    }' "$land_target/xtask" "$(cd "$here/.." && pwd -P)"
}
usage() { sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d; s/^# \{0,1\}//' >&2; exit 2; }

while [ $# -gt 0 ]; do
  case "$1" in
    --local) local_gate=1 ;;
    --no-push) push=0 local_gate=1 ;;
    --allow-unsigned) allow_unsigned=1 ;;
    --allow-gate-change) allow_gate_change=1 ;;
    --remote | --branch | --author | --repo | --limit)
      [ $# -ge 2 ] || usage
      case "$1" in --remote) remote="$2" ;; --branch) branch="$2" ;; --repo) repo="$2" ;;
        --limit) limit="$2" ;; *) owner="$2" ;; esac
      shift ;;
    -h | --help) usage ;;
    -*) echo "land: unknown option $1" >&2; usage ;;
    *) requested+=("$1") ;;
  esac
  shift
done
[ "${#requested[@]}" -gt 0 ] || usage
[[ "$limit" =~ ^[1-9][0-9]{0,4}$ ]] || usage

root="$(git rev-parse --show-toplevel)"
cd "$root"
[ -z "$(git status --porcelain)" ] || die "the checkout is dirty; commit, stash or remove the changes first"
cache_base="${XDG_CACHE_HOME:-}"
case "$cache_base" in /*) ;; *) cache_base="$HOME/.cache" ;; esac
land_target="$cache_base/jfastlsp/land-xtask"
mkdir -p "$land_target" || die "cannot create $land_target"
land_target="$(cd "$land_target" && pwd -P)"
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
  mkdir -p "$CARGO_TARGET_DIR" || die "cannot create $CARGO_TARGET_DIR"
  gate_target="$(cd "$CARGO_TARGET_DIR" && pwd -P)"
  case "$gate_target/" in "$land_target"/*) die "CARGO_TARGET_DIR $gate_target is the tree check's own target directory ($land_target); give the gate another" ;; esac
  case "$land_target/" in "$gate_target"/*) die "CARGO_TARGET_DIR $gate_target holds the tree check's own target directory ($land_target); give the gate another" ;; esac
fi
prune_builds || echo "land: could not look through the old builds in $land_target/xtask" >&2
room "$land_target" "$GITHUB_FREE"
room "${TMPDIR:-/tmp}" "$GITHUB_FREE"
[ "$local_gate" -eq 0 ] || room "${CARGO_TARGET_DIR:-${TMPDIR:-/tmp}}" "$LOCAL_FREE"
commits=()
for ref in "${requested[@]}"; do
  sha="$(git rev-parse --verify --quiet "$ref^{commit}")" || die "$ref is not a commit"
  commits+=("$sha")
done

# The repository on GitHub, from the remote's address when --repo does not name it.
if [ -z "$repo" ]; then
  address="$(git remote get-url "$remote" 2>/dev/null)" || die "no remote $remote"
  case "$address" in
    https://github.com/* | ssh://git@github.com/* | git@github.com:*)
      repo="${address#*github.com?}"
      repo="${repo%.git}" ;;
  esac
fi
if [ "$local_gate" -eq 0 ]; then
  [[ "$repo" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] ||
    die "$remote is no repository of github.com; name it with --repo OWNER/NAME, or run the gate here with --local"
  command -v gh >/dev/null 2>&1 || die "gh is missing, and GitHub's runs are read with it; --local runs the gate here"
fi

# Runs a command that uses the network, with its standard output in the file $1 and for at most DEADLINE
# seconds. In the background, for bash acts on a signal only once what it runs in the foreground has
# ended. A machine without `timeout` (macOS) has no deadline.
net() {
  local out="$1" bound=()
  shift
  if command -v timeout >/dev/null 2>&1; then bound=(timeout -k 5 "$DEADLINE"); fi
  ${bound[@]+"${bound[@]}"} "$@" >"$out" &
  wait "$!"
}
# This checkout's xtask on GitHub's answers, built before by `check_tree`.
asks() { net "$1" env CARGO_TARGET_DIR="$land_target" bash "$here/xtask.sh" candidate "${@:2}"; }

# What the landing does now, since when, and what each step of this try before it took.
doing=""
doing_since=0
took=""
step() {
  if [ -n "$doing" ]; then took+="$((SECONDS - doing_since)) $doing"$'\n'; fi
  doing="$1"
  doing_since=$SECONDS
}
# Whole seconds, the slowest step first.
say_times() {
  local seconds what
  step ""
  [ -n "$took" ] || return 0
  echo "land: seconds by step" >&2
  while read -r seconds what; do printf 'land: %d s  %s\n' "$seconds" "$what" >&2; done < <(printf %s "$took" | sort -s -k1,1nr)
  took=""
}

work=""
# The commit that is a candidate now, and its branch; `placed` once the remote is known to have it there.
candidate=""
place=""
placed=""
pushing=""
# Cancels the runs of the candidate $1 that are not over. 0 when there was one, or none could be read.
cancel_runs() {
  local id some=1
  if ! asks "$work/left" unfinished "$repo" "$1"; then
    echo "land: could not read which runs of $1 are left; cancel them by hand" >&2
    return 0
  fi
  while read -r id; do
    [ -n "$id" ] || continue
    some=0
    net /dev/null gh api --method POST "repos/$repo/actions/runs/$id/cancel" --silent 2>/dev/null ||
      echo "land: could not cancel run $id of $1; cancel it by hand" >&2
  done <"$work/left"
  return "$some"
}
# Ends a candidate that has not landed. Its runs are asked for twice when there is none, for GitHub lists a
# run some seconds after the push that starts it. Never fails: a landing that ends must end, so what
# could not be done is said.
drop_candidate() {
  local sha="$candidate" there=0
  [ -n "$sha" ] || return 0
  candidate=""
  if [ -z "$placed" ]; then is_at "$place" "$sha" || there=$?; fi
  if [ "$there" -eq 1 ]; then
    echo "land: the push of $sha to $place was stopped, and $remote does not have it now; if it comes there yet, its runs go on to their end" >&2
    return 0
  fi
  if ! cancel_runs "$sha"; then
    sleep 10 || true
    cancel_runs "$sha" ||
      echo "land: no run of $sha was left to cancel; one that GitHub starts only now goes on to its end, and nothing reads it" >&2
  fi
  if [ "$there" -eq 0 ]; then
    echo "land: $place stays on $remote with $sha, which has not landed; the owner can delete it on GitHub" >&2
  else
    echo "land: $place may be on $remote with $sha, which has not landed: $remote could not be asked" >&2
  fi
}
# Whether the branch $1 is at $2 on the remote now: 0 when it is, 1 when it is not, 2 when the remote does not say.
is_at() {
  local now=""
  net "$work/at" git ls-remote "$remote" "refs/heads/$1" || return 2
  read -r now _ <"$work/at" || true
  [ "$now" = "$2" ]
}
# Chooses the branch of the candidate $1, into `place`: the lowest number whose tip $1 is on top of, so
# that a plain push moves it, or the lowest that is free. A tip that is not here is no ancestor.
choose_place() {
  local sha="$1" tip ref n best="" free=1 taken=" "
  net "$work/places" git ls-remote "$remote" "refs/heads/candidate/*" || die "cannot list the candidates on $remote"
  while read -r tip ref; do
    n="${ref#refs/heads/candidate/}"
    [ "$tip" != "$sha" ] || die "$sha is at candidate/$n already, so a push of it starts no run; land again, which makes a new commit"
    [[ "$n" =~ ^[1-9][0-9]{0,5}$ ]] || continue
    taken+="$n "
    if git merge-base --is-ancestor "$tip" "$sha" 2>/dev/null && { [ -z "$best" ] || [ "$n" -lt "$best" ]; }; then best="$n"; fi
  done <"$work/places"
  while [[ "$taken" == *" $free "* ]]; do free=$((free + 1)); done
  place="candidate/${best:-$free}"
}
# Names the branches of candidates that never landed, as `choose_place` listed them, now that $1 has.
left_behind() {
  local tip ref
  while read -r tip ref; do
    git merge-base --is-ancestor "$tip" "$1" 2>/dev/null ||
      echo "land: ${ref#refs/heads/} is left from a candidate that did not land; the owner can delete it on GitHub" >&2
  done <"$work/places"
}
cleanup() {
  local waiting landed=0
  # A second interrupt does not stop the clean-up, whose calls have a deadline.
  trap '' INT TERM HUP
  for waiting in $(jobs -p); do kill "$waiting" 2>/dev/null || true; done
  if [ -n "$pushing" ]; then
    is_at "$branch" "$pushing" || landed=$?
    # Its runs are over, and green. Nothing here says of a commit that landed, or may have, that it did not.
    case "$landed" in
      0) echo "land: stopped, and $pushing has landed on $remote/$branch" >&2; candidate="" ;;
      2) echo "land: stopped, and $pushing may have landed: $remote could not be asked what $branch is" >&2; candidate="" ;;
    esac
  fi
  pushing=""
  drop_candidate
  if [ -n "$work" ]; then
    git -C "$root" worktree remove --force "$work/tree" >/dev/null 2>&1 || true
    rm -rf "$work"
  fi
  say_times
}
trap cleanup EXIT
# An interrupt ends the script by `exit`, so that the EXIT trap always runs.
on_signals() {
  trap 'exit 130' INT
  trap 'exit 143' TERM HUP
}
on_signals

# This checkout's own xtask, built where no gated code can write (see check_tree).
ours() { CARGO_TARGET_DIR="$land_target" bash "$here/xtask.sh" "$@"; }

# The landing checkout's own xtask (`tool-config`, scripts/xtask.sh) on the tree $1 after the
# cherry-pick of $2, before anything there runs: mise runs code from a trusted configuration as it
# loads it, and cargo (even the `cargo update` that resolves a Cargo.lock conflict) runs a
# configured rustc-wrapper and the toolchain a rust-toolchain file names (FND-09, its review's G2).
# xtask is built from this checkout and from outside the tree, so the tree steers nothing of it,
# into $land_target, which no gate is given, so no gated code left the binary it runs (XT-02).
check_tree() {
  ours tool-config "$1" >&2 ||
    die "the tree after the cherry-pick of $2 has tool configuration outside its allowlist (above); nothing in it was run"
}

# Resolve the two conflicts land.sh may resolve, in the worktree $1 (cherry-pick of $2); abort on
# any other. Every command is checked: this runs where `set -e` is off.
resolve_conflicts() {
  local tree="$1" file others=() lock=0 index=0 files
  check_tree "$tree" "$2"
  files="$(git -C "$tree" diff --name-only --diff-filter=U)" || die "cannot list the conflicts"
  [ -n "$files" ] || die "cherry-pick of $2 failed: $3"
  while IFS= read -r file; do
    case "$file" in
      Cargo.lock) lock=1 ;;
      doc/adr/README.md) index=1 ;;
      *) others+=("$file") ;;
    esac
  done <<<"$files"
  [ "${#others[@]}" -eq 0 ] || die "cherry-pick of $2 conflicts in files land.sh does not resolve: ${others[*]}"
  if [ "$index" -eq 1 ]; then
    local f="doc/adr/README.md" t
    t="$(mktemp -d)" || die "cannot make a temporary directory"
    git -C "$tree" show :1:"$f" >"$t/base" 2>/dev/null || : >"$t/base"
    git -C "$tree" show :2:"$f" >"$t/ours" 2>/dev/null || die "$f was deleted on one side; resolve it by hand"
    git -C "$tree" show :3:"$f" >"$t/theirs" 2>/dev/null || die "$f was deleted on one side; resolve it by hand"
    # Only index rows may be in conflict: the plain merge shows the hunks, which must hold rows only.
    git merge-file -p "$t/ours" "$t/base" "$t/theirs" >"$t/plain" || true
    awk '/^<<<<<<< /{in_hunk=1; next} /^>>>>>>> /{in_hunk=0; next} /^=======$/{next}
         in_hunk && $0 !~ /^\| \[[0-9][0-9][0-9][0-9]\]\(/ {bad=1}
         END{exit bad}' "$t/plain" || die "$f conflicts outside the index rows; resolve it by hand"
    git merge-file --union -p "$t/ours" "$t/base" "$t/theirs" >"$tree/$f" || true
    rm -rf "$t"
    bash "$here/adr-index.sh" sort "$tree/doc/adr" || die "cannot sort the ADR index"
    git -C "$tree" add -- "$f" || die "cannot stage $f"
  fi
  if [ "$lock" -eq 1 ]; then
    git -C "$tree" checkout --ours -- Cargo.lock || die "Cargo.lock has no integration side; resolve it by hand"
    (cd "$tree" && cargo update --workspace --quiet) || die "cargo update -w failed while resolving Cargo.lock"
    echo "land: Cargo.lock re-resolved over integration's; diff against the lane's own:" >&2
    git -C "$tree" diff "$2" -- Cargo.lock >&2 || true
    git -C "$tree" add -- Cargo.lock || die "cannot stage Cargo.lock"
  fi
  GIT_EDITOR=true git -C "$tree" cherry-pick --continue >/dev/null 2>&1 || die "could not continue the cherry-pick of $2"
}

# Keeps the log of the job $1, named $2, of the candidate $3.
keep_log() {
  local logs="$cache_base/jfastlsp/land-logs"
  if mkdir -p "$logs" && net "$work/log" gh api "repos/$repo/actions/jobs/$1/logs" 2>/dev/null &&
    mv "$work/log" "$logs/$3-$1.log"; then
    echo "land: the log of '$2': $logs/$3-$1.log" >&2
  else
    echo "land: '$2' has no log that can be read: https://github.com/$repo/actions" >&2
  fi
}

# Pushes $1 (on top of $2, from the worktree $3) to a candidate branch and waits for its runs: 0
# when all that must be is green, 10 when $branch moved meanwhile; anything else aborts.
gate_on_github() {
  local sha="$1" base="$2" tree="$3" since=$SECONDS unread=0 rc=0 now id name
  git -C "$tree" diff --name-only --no-renames "$base" "$sha" >"$work/changed" || die "cannot list what the commits change"
  step "scan for secrets"
  ours candidate secrets "$tree" >&2 || die "the secrets scan is not clean (above); nothing was pushed anywhere"
  step "push the candidate and wait for its runs"
  choose_place "$sha"
  candidate="$sha"
  placed=""
  # Never forced: of two landings that chose the same branch the second is refused.
  if ! net /dev/null git push --quiet "$remote" "$sha:refs/heads/$place"; then
    is_at "$place" "$sha" || rc=$?
    if [ "$rc" -eq 1 ]; then candidate=""; fi # a push that failed left nothing there
    [ "$rc" -eq 0 ] || die "cannot push $place; when another landing has just taken it, run land.sh once more"
  fi
  placed=1
  echo "land: $sha is pushed to $place; waiting for its runs: https://github.com/$repo/commit/$sha/checks" >&2
  while :; do
    # A failure to read is not a moved branch: the push at the end, a fast-forward or refused, decides.
    if net "$work/main" git ls-remote "$remote" "refs/heads/$branch" && read -r now _ <"$work/main" && [ "$now" != "$base" ]; then
      return 10
    fi
    rc=0
    asks "$work/failed" verdict "$repo" "$sha" "$work/changed" || rc=$?
    case "$rc" in
      0) return 0 ;;
      3) unread=0 ;;
      4 | 124 | 137) # the last two: its deadline
        unread=$((unread + 1))
        [ "$unread" -lt "$UNREADABLE" ] || die "GitHub's answer could not be read $unread times in a row (above); $branch was not moved" ;;
      *)
        while read -r id name; do
          [ -z "$id" ] || keep_log "$id" "$name" "$sha"
        done <"$work/failed"
        die "$sha is not green (above); $branch was not moved" ;;
    esac
    [ $((SECONDS - since)) -lt "$limit" ] || die "$sha is not green after $limit seconds (above: what is missing); $branch was not moved"
    # In the background, so that an interrupt does not wait for its end.
    sleep "$POLL" &
    wait "$!" || true
  done
}

# After --local no run has seen what landed, and a push to $branch starts none of the gate's: start
# them there, the JDK's names too, whether the commits touch them or not.
start_runs() {
  local call args
  for call in "ci.yml" "bench.yml gate" "bench.yml precision" "jdk-names.yml"; do
    args=(--method POST "repos/${repo:-OWNER/NAME}/actions/workflows/${call%% *}/dispatches" -f "ref=$branch")
    case "$call" in *" "*) args+=(-f "inputs[job]=${call#* }") ;; esac
    if [ -n "$repo" ] && net /dev/null gh api "${args[@]}" --silent 2>/dev/null; then
      echo "land: started $call on $branch; nothing on GitHub had checked this commit" >&2
    else
      echo "land: nothing on GitHub has checked this commit; start it by hand: gh api ${args[*]}" >&2
    fi
  done
}

# One try: 0 landed, 10 the push lost a race (fetch and retry), anything else aborted. Called in a
# `||` list, where `set -e` is off, so every command that can fail carries its own `|| die`.
attempt() {
  local base tree head sha n why who changed gate file rc now
  step "fetch, cherry-pick and check the tree"
  net /dev/null git fetch --quiet "$remote" || die "cannot fetch $remote"
  base="$(git rev-parse --verify --quiet "refs/remotes/$remote/$branch^{commit}")" ||
    die "$remote/$branch does not exist"
  work="$(mktemp -d "${TMPDIR:-/tmp}/land.XXXXXX")" || die "cannot make a temporary directory"
  tree="$work/tree"
  git worktree add --quiet --detach "$tree" "$base" || die "cannot create the worktree"
  for sha in "${commits[@]}"; do
    echo "land: cherry-pick $(git log -1 --format='%h %s' "$sha")" >&2
    if ! why="$(git -C "$tree" cherry-pick "$sha" 2>&1)"; then resolve_conflicts "$tree" "$sha" "$why"; fi
    check_tree "$tree" "$sha"
  done
  head="$(git -C "$tree" rev-parse HEAD)" || die "cannot read the merged head"
  [ "$head" != "$base" ] || die "nothing to land: the commits change nothing on $remote/$branch"

  (cd "$tree" && bash "$here/dco-check.sh" "$base..HEAD") >&2 || die "a commit lacks its author's sign-off"
  for sha in $(git -C "$tree" rev-list --reverse "$base..$head"); do
    who="$(git -C "$tree" log -1 --format='%an <%ae>' "$sha")"
    [ "$who" = "$owner" ] || die "$(git -C "$tree" log -1 --format=%h "$sha") is authored by $who, not the owner identity of ADR 0003 (--author overrides)"
    n="$(git -C "$tree" cat-file commit "$sha" | sed '/^$/q' | grep -c '^gpgsig' || true)"
    if [ "$n" -eq 0 ] && [ "$allow_unsigned" -eq 0 ]; then
      die "$(git -C "$tree" log -1 --format=%h "$sha") is not signed (the environment signs; --allow-unsigned waives this)"
    fi
  done
  # Both names of a file that was moved; one with a character that git quotes is not on the list.
  changed="$(git -C "$tree" diff --name-only --no-renames "$base" "$head")" ||
    die "cannot list what the commits change"
  gate="$(while IFS= read -r file; do
    if ! [[ "$file" =~ $PRODUCT ]] || [ "$file" = "$NOT_PROSE" ]; then echo "land:   $file"; fi
  done <<<"$changed")"
  if [ -n "$gate" ]; then
    echo "land: THESE COMMITS CHANGE FILES THAT MAY BE PART OF WHAT JUDGES THEM:" >&2
    echo "$gate" >&2
    [ "$allow_gate_change" -eq 1 ] || die "have the files above reviewed as a change of what judges, then give --allow-gate-change"
  fi
  if [ "$local_gate" -eq 1 ]; then
    echo "land: just check on the merged tree ($(git -C "$tree" rev-parse --short "$head"))" >&2
    step "just check"
    (cd "$tree" && just check) || die "just check failed; nothing was pushed"
  else
    rc=0
    gate_on_github "$head" "$base" "$tree" || rc=$?
    [ "$rc" -eq 0 ] || return "$rc"
  fi
  step "move $branch"
  changed="$(git -C "$tree" status --porcelain)" || die "cannot read the gated tree's status"
  [ "$(git -C "$tree" rev-parse HEAD)" = "$head" ] && [ -z "$changed" ] ||
    die "the gate changed the tree, so what was gated is not what would be pushed: $(tr '\n' ' ' <<<"$changed")"
  git update-ref refs/land/last "$head" || die "cannot record refs/land/last"
  if [ "$push" -eq 0 ]; then
    echo "land: --no-push: green on $head (kept as refs/land/last); nothing pushed"
    return 0
  fi
  pushing="$head"
  if ! net /dev/null git push --quiet "$remote" "$head:refs/heads/$branch"; then
    net /dev/null git fetch --quiet "$remote" || die "cannot fetch $remote after the push that failed"
    now="$(git rev-parse "refs/remotes/$remote/$branch")" || die "cannot read $remote/$branch"
    if [ "$now" != "$head" ]; then
      pushing=""
      [ "$now" = "$base" ] || return 10
      die "the push to $remote $branch was refused"
    fi
    echo "land: the push failed here, and $remote has it all the same" >&2
  fi
  pushing=""
  echo "land: landed $head on $remote/$branch"
  if [ "$local_gate" -eq 1 ]; then start_runs; else
    candidate=""
    left_behind "$head"
  fi
  if git merge-base --is-ancestor "refs/heads/$branch" "$head" 2>/dev/null; then
    if [ "$(git symbolic-ref --quiet --short HEAD || true)" = "$branch" ]; then
      git merge --ff-only --quiet "$head" || true
    else
      git branch -f "$branch" "$head" >/dev/null 2>&1 || true
    fi
  fi
  return 0
}

rc=0
attempt || rc=$?
if [ "$rc" -eq 10 ]; then
  echo "land: $remote/$branch moved; redoing the cherry-pick and the gate once" >&2
  cleanup
  on_signals
  work=""
  rc=0
  attempt || rc=$?
  [ "$rc" -ne 10 ] || die "$remote/$branch moved again; run land.sh once more"
fi
exit "$rc"
