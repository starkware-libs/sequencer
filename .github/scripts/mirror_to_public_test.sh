#!/usr/bin/env bash
# Tests mirror_to_public.sh against throwaway local repositories: which refs are published, and how
# long they wait. Needs bash 4+ and GNU date. Works in new temporary directories, deletes nothing.
set -euo pipefail

SCRIPT="$(cd "$(dirname "$0")" && pwd)/mirror_to_public.sh"
ROOT=$(mktemp -d)
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com
export GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com
failed=0

# A stand-in for `gh`: answers with the runs in $GH_RUNS, "TAG SHA AGE_DAYS" a line, through the
# script's own filter.
mkdir "$ROOT/bin"
cat >"$ROOT/bin/gh" <<'GH'
#!/usr/bin/env bash
[ "${GH_FAILS:-false}" != true ] || exit 1
for arg in "$@"; do
  case "$arg" in branch=*) branch=${arg#branch=} ;; esac
  filter=$arg
done
while read -r tag sha age; do
  [ "$tag" = "$branch" ] || continue
  jq -n --arg sha "$sha" --arg at "$(date -u -d "-$((age * 86400)) seconds" +%Y-%m-%dT%H:%M:%SZ)" \
    '{head_sha: $sha, created_at: $at}'
done <"$GH_RUNS" | jq -s '{workflow_runs: .}' | jq -r "$filter"
GH
chmod +x "$ROOT/bin/gh"
export PATH="$ROOT/bin:$PATH" DEV_REPO=o/r

# pushed TAG AGE_DAYS: records that TAG was pushed AGE_DAYS ago, where it is now.
pushed() { echo "$1 $(git -C "$W" rev-parse "$1^{commit}") $2" >>"$GH_RUNS"; }

# commit AGE_DAYS MESSAGE: an empty commit on the current branch, dated AGE_DAYS ago.
commit() {
  local when
  when=$(date -u -d "-$(($1 * 86400)) seconds" '+%Y-%m-%d %H:%M:%S +0000')
  GIT_AUTHOR_DATE="$when" GIT_COMMITTER_DATE="$when" git -C "$W" commit -q --allow-empty -m "$2"
}

# setup: main is public up to a 30-day-old commit; dev has a 10-day-old and a 3-day-old one on top.
setup() {
  T=$(mktemp -d "$ROOT/case.XXXXXX")
  W="$T/work"
  PUB="$T/pub.git"
  export GH_RUNS="$T/runs"
  : >"$GH_RUNS"
  git init -q -b main "$W"
  git init -q --bare -b main "$T/dev.git"
  git init -q --bare -b main "$PUB"
  commit 30 base
  git -C "$W" push -q "$PUB" main
  commit 10 old
  git -C "$W" tag v1.0.0
  commit 3 recent
  git -C "$W" tag v1.0.1
}

# run DELAY [VAR=VALUE...]: publishes $W to $PUB; sets rc, status and R, the run's directory.
run() {
  local delay=$1
  shift
  R=$(mktemp -d "$T/run.XXXXXX")
  git -C "$W" push -q --mirror "$T/dev.git"
  git clone -q "$T/dev.git" "$R/clone"
  rc=0
  (cd "$R/clone" && env RUNNER_TEMP="$R" GITHUB_OUTPUT="$R/out" \
    GITHUB_STEP_SUMMARY="$R/summary" PUBLIC_URL="$PUB" DELAY="$delay" DRY_RUN=false \
    "$@" bash "$SCRIPT") >"$R/log" 2>&1 || rc=$?
  status=$(sed -n 's/^status=//p' "$R/out" 2>/dev/null || true)
}

# public REF: the subject of the commit at REF in the public repository, or `none`.
public() { git -C "$PUB" log -1 --format=%s "$1" -- 2>/dev/null || echo none; }

check() { # check NAME EXPECTED ACTUAL
  if [ "$2" = "$3" ]; then
    echo "ok: $1"
  else
    echo "FAILED: $1: expected '$2', got '$3'"
    sed 's/^/    /' "$R/log"
    failed=1
  fi
}

setup
run 7d
check "7d publishes" "0 published" "$rc $status"
check "7d stops at the 10-day-old commit" old "$(public main)"
check "a tag on a published commit is published" old "$(public v1.0.0)"
check "a tag on an unpublished commit is held" none "$(public v1.0.1)"
run 7d
check "a second run has nothing to do" "0 up_to_date" "$rc $status"

setup
for delay in now 0 6d 2d 167h "2 days ago" "$(date -u -d '-2 days' '+%Y-%m-%d %H:%M')"; do
  run "$delay"
  check "delay '$delay' is refused" "1 base" "$rc $(public main)"
done
for delay in soon 7 2x 2026-02-30 2999-01-01 7d- -7d ""; do
  run "$delay" ALLOW_EARLY=true
  check "delay '$delay' is not understood" "1 base" "$rc $(public main)"
done
run now DRY_RUN=true
check "a dry run takes any delay and pushes nothing" "0 dry_run base" "$rc $status $(public main)"
run now ALLOW_EARLY=true
check "an admin's early run publishes everything" "0 recent" "$rc $(public main)"

for delay in 7d 1w 168h "7 days ago" "$(date -u -d '-8 days' '+%Y-%m-%d %H:%M')"; do
  setup
  run "$delay"
  check "delay '$delay' is accepted" "0 old" "$rc $(public main)"
done

setup
for i in 1 2 3 4 5 6; do git -C "$W" tag "PRIVACY-0.14.4-RC.$i" v1.0.0; done
# Logs the number of tags in each push.
cat >"$PUB/hooks/pre-receive" <<'HOOK'
#!/bin/sh
grep -c refs/tags/ >>"$GIT_DIR/pushes" || true
HOOK
chmod +x "$PUB/hooks/pre-receive"
run 7d
check "branches go first, then tags, at most three in a push" "0 0 3 3 1" \
  "$rc $(xargs <"$PUB/pushes")"
check "every tag is published" 7 "$(git -C "$PUB" tag | wc -l | tr -d ' ')"

setup
for branch in main-v0.14.5 main-v10.20.30 main-v0.14.0-prod2 main-v0.14.5-topic main-v9 main-v0.14 \
  main-v0.14.5.1 main-next feature; do
  git -C "$W" branch "$branch" v1.0.0
done
git -C "$W" checkout -q -b topic v1.0.0
commit 10 topic
git -C "$W" tag APOLLO-topic
run 7d
published=$(git -C "$PUB" for-each-ref --format='%(refname:lstrip=2)' refs/heads | xargs)
check "only release branches are published" \
  "main main-v0.14.5 main-v10.20.30" "$published"
check "a release tag on a feature branch is held" none "$(public APOLLO-topic)"

setup
git -C "$W" branch main-v0.14.4 v1.0.0
git -C "$W" checkout -q --detach
commit 20 public-only
git -C "$W" push -q "$PUB" HEAD:refs/heads/main-v0.14.4
git -C "$W" checkout -q main
run 7d
check "a diverged branch fails the run and is left alone" "1 diverged public-only" \
  "$rc $status $(public main-v0.14.4)"
check "the other branches are still published" old "$(public main)"
check "the report starts with the diverged branch" DIVERGED \
  "$(head -n 1 "$R/refs.txt" | cut -d' ' -f1)"

setup
git -C "$W" push -q "$PUB" main~2:refs/tags/v1.0.0
run 7d
check "a moved tag fails the run and is left alone" "1 diverged base" \
  "$rc $status $(public v1.0.0)"

# feature: a feature branch with two 20-day-old commits on the unpublished 10-day-old one.
feature() {
  git -C "$W" checkout -q -b "$1" v1.0.0
  commit 20 "$1-1"
  commit 20 "$1"
}
setup
feature waited && git -C "$W" tag PRIVACY-0.14.0-RC.0 && pushed PRIVACY-0.14.0-RC.0 8
feature fresh && git -C "$W" tag PRIVACY-0.14.1-RC.0 && pushed PRIVACY-0.14.1-RC.0 6
feature unknown && git -C "$W" tag PRIVACY-0.14.2-RC.0
feature moved && git -C "$W" tag PRIVACY-0.14.3-RC.0 v1.0.1 && pushed PRIVACY-0.14.3-RC.0 9
git -C "$W" tag -f PRIVACY-0.14.3-RC.0 moved >/dev/null
feature again && git -C "$W" tag PRIVACY-0.14.4-RC.0
pushed PRIVACY-0.14.4-RC.0 9 && pushed PRIVACY-0.14.4-RC.0 1
for tag in PRIVACY-0.14.3-TEST.0 PRIVACY-0.14.2-RC.8-screening-v2 PRIVACY-0.14-RC.1 PRIVACY-x; do
  git -C "$W" tag "$tag" waited && pushed "$tag" 9
  git -C "$W" tag "$tag-main" v1.0.0
done
git -C "$W" tag PRIVACY-0.14.9-RC.12 v1.0.0
feature apollo && git -C "$W" tag APOLLO-1 && pushed APOLLO-1 9
git -C "$W" tag -a -m x PRIVACY-0.14.5-RC.0 waited && pushed PRIVACY-0.14.5-RC.0 8
run 7d GH_FAILS=true
check "if GitHub does not answer, PRIVACY tags wait and branches do not" "0 old none" \
  "$rc $(public main) $(public PRIVACY-0.14.0-RC.0)"
run 7d
check "a PRIVACY tag on a feature branch is published after the delay" "0 published waited" \
  "$rc $status $(public PRIVACY-0.14.0-RC.0)"
check "an annotated one too" waited "$(public PRIVACY-0.14.5-RC.0)"
check "the report says how much code it adds" \
  "$(git -C "$W" rev-parse waited | cut -c1-10), from a feature branch, publishes 2 more commits" \
  "$(sed -n 's/^tag PRIVACY-0.14.0-RC.0: //p' "$R/refs.txt")"
check "one pushed 6 days ago waits, whatever its commit's date" none "$(public PRIVACY-0.14.1-RC.0)"
check "one with no record of its push waits" none "$(public PRIVACY-0.14.2-RC.0)"
check "one that was moved waits from the move" none "$(public PRIVACY-0.14.3-RC.0)"
check "one pushed again waits from the last push" none "$(public PRIVACY-0.14.4-RC.0)"
check "an APOLLO tag on a feature branch is never published" none "$(public APOLLO-1)"
check "of the PRIVACY tags, only release candidates are published" \
  "PRIVACY-0.14.0-RC.0 PRIVACY-0.14.5-RC.0 PRIVACY-0.14.9-RC.12" \
  "$(git -C "$PUB" tag -l 'PRIVACY-*' | xargs)"
check "no feature branch is published" main \
  "$(git -C "$PUB" for-each-ref --format='%(refname:lstrip=2)' refs/heads | xargs)"

run 7d ONLY_TAG=PRIVACY-0.14.1-RC.0
check "one tag still waits for the delay" "1 none" "$rc $(public PRIVACY-0.14.1-RC.0)"
run now ONLY_TAG=PRIVACY-0.14.1-RC.0
check "one tag early is refused without an admin" "1 none" "$rc $(public PRIVACY-0.14.1-RC.0)"
run now ONLY_TAG=PRIVACY-0.14.1-RC.0 DRY_RUN=true
check "one tag early, dry run" "0 dry_run none" "$rc $status $(public PRIVACY-0.14.1-RC.0)"
run now ONLY_TAG=APOLLO-1 ALLOW_EARLY=true
check "an APOLLO tag on a feature branch is refused to an admin too" "1 none" \
  "$rc $(public APOLLO-1)"
for tag in nope main v1.0.0-nope '--all' 'PRIVACY-*' PRIVACY-0.14.3-TEST.0; do
  run now ONLY_TAG="$tag" ALLOW_EARLY=true
  check "'$tag' is not a release tag" "1 old" "$rc $(public main)"
done
run now ONLY_TAG=PRIVACY-0.14.1-RC.0 ALLOW_EARLY=true
check "an admin publishes one tag early, and nothing else" "0 published fresh old none none" \
  "$rc $status $(public PRIVACY-0.14.1-RC.0) $(public main) $(public v1.0.1) \
$(public PRIVACY-0.14.2-RC.0)"
run now ONLY_TAG=v1.0.1 ALLOW_EARLY=true
check "a tag on main early leaves main where it is" "0 recent old" \
  "$rc $(public v1.0.1) $(public main)"
run now ONLY_TAG=v1.0.1 ALLOW_EARLY=true
check "a tag that is already public" "0 up_to_date" "$rc $status"
run now ALLOW_EARLY=true
check "main catches up later" "0 recent" "$rc $(public main)"

setup
PUB="$T/empty.git"
git init -q --bare "$PUB"
run 7d
check "an empty public repository is refused" 1 "$rc"

exit "$failed"
