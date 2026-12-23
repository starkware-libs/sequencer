#!/usr/bin/env bash
# Publishes this private repository to the public one at PUBLIC_URL: `main`, every `main-vX.Y.Z`
# branch, and the release tags (v*, APOLLO-*, PRIVACY-X.Y.Z-RC.N) whose commit is on one of those.
# Only ever moves forward: no force, no deletes. Feature branches are never published, nor are the
# release tags cut from them, which are only counted in the report. The exception is
# PRIVACY-X.Y.Z-RC.N: pushing such a tag on a feature branch publishes the tag and the code under
# it, once the tag has waited for the delay. The public transaction prover image is built from it.
# Any other PRIVACY-* tag is internal and never published.
# Run by .github/workflows/mirror_to_public.yml from a full clone. Tested by
# mirror_to_public_test.sh. Based on starknet-l1's publish.sh.
#
# Environment:
#   PUBLIC_URL  the public repository to push to, with its credentials
#   DELAY       how long a commit waits on its branch before it is published: now, a duration such
#               as 30m, 6h, 2d, 1w, 3mo, 1y or 1d12h, "N days ago", or a UTC date "2026-12-10 12:00"
#   DRY_RUN     true: report what would be published and check the push, push nothing
#   ALLOW_EARLY true: accept a delay under MIN_DELAY_DAYS. The workflow sets it only for a run
#               that an admin started by hand.
#   ONLY_TAG    publish this release tag, with the code under it, and nothing else. Optional.
#   DEV_REPO    this repository (owner/name), where `gh` looks up when a tag was pushed
#
# Writes status (published, dry_run, up_to_date or diverged), mode and count (refs) to
# GITHUB_OUTPUT, the refs to $RUNNER_TEMP/refs.txt, and a report to GITHUB_STEP_SUMMARY.
set -euo pipefail

: "${PUBLIC_URL:?}" "${DELAY:?}" "${GITHUB_OUTPUT:?}" "${GITHUB_STEP_SUMMARY:?}" "${RUNNER_TEMP:?}"
DRY_RUN="${DRY_RUN:-false}"
ALLOW_EARLY="${ALLOW_EARLY:-false}"
ONLY_TAG="${ONLY_TAG:-}"
# The shortest delay of a run that publishes, unless ALLOW_EARLY is true.
MIN_DELAY_DAYS=7
REFS="$RUNNER_TEMP/refs.txt"
: >"$REFS"

# Only main and main-vX.Y.Z are published: nothing with a suffix, such as main-v0.14.5-<topic>.
BRANCH_RE='^main(-v[0-9]+\.[0-9]+\.[0-9]+)?$'
TAG_RE='^(v[0-9]|APOLLO-|PRIVACY-[0-9]+\.[0-9]+\.[0-9]+-RC\.[0-9]+$)'
# Runs on every push of a PRIVACY-* tag.
PROVER_WORKFLOW=starknet_transaction_prover_docker_publish.yml

# Printed on one line, since a printed line that starts with `::` is a command to the runner.
DELAY_SHOWN=$(printf '%s' "$DELAY" | tr '\r\n' '  ')

out() { echo "$1=$2" >>"$GITHUB_OUTPUT"; }
report() { echo "$*" | tee -a "$GITHUB_STEP_SUMMARY"; }

# The cutoff for `git rev-list --before`, as an exact UTC time in the past, or `now`. Anything
# else is refused: git reads a date it does not understand as the current time, which would
# publish everything at once, and GNU date moves an impossible date such as 2026-02-30 to
# another day. Every time is computed here and checked, so git is only given one it reads
# exactly.
cutoff() {
  local raw="$1" spec rest n unit seconds=0 now when day time sec normal
  now=$(date -u +%s) || return 1
  spec=$(printf '%s' "$raw" | tr '[:upper:]' '[:lower:]' | tr -d '[:space:]')
  if [ "$spec" = now ] || [ "$spec" = 0 ]; then
    echo now
    return 0
  fi
  # "2 days ago" is read as 2d.
  if [[ "$spec" =~ ^([0-9]{1,6})(second|minute|hour|day|week|month|year)s?ago$ ]]; then
    case "${BASH_REMATCH[2]}" in
      second) unit=s ;; minute) unit=m ;; hour) unit=h ;; day) unit=d ;;
      week) unit=w ;; month) unit=mo ;; year) unit=y ;;
    esac
    spec="${BASH_REMATCH[1]}$unit"
  fi
  # At most six digits a number, so the sum cannot overflow.
  if [[ "$spec" =~ ^([0-9]{1,6}(mo|s|m|h|d|w|y))+$ ]]; then
    rest="$spec"
    while [ -n "$rest" ]; do
      # The rest must start with a digit, so `2mo` is two months and not two minutes and an `o`.
      [[ "$rest" =~ ^([0-9]+)(mo|s|m|h|d|w|y)([0-9].*)?$ ]] || return 1
      n=$((10#${BASH_REMATCH[1]}))
      unit=${BASH_REMATCH[2]}
      rest=${BASH_REMATCH[3]}
      case "$unit" in
        s) seconds=$((seconds + n)) ;;
        m) seconds=$((seconds + n * 60)) ;;
        h) seconds=$((seconds + n * 3600)) ;;
        d) seconds=$((seconds + n * 86400)) ;;
        w) seconds=$((seconds + n * 604800)) ;;
        mo) seconds=$((seconds + n * 2592000)) ;;
        y) seconds=$((seconds + n * 31536000)) ;;
      esac
    done
    when=$((now - seconds))
    [ "$when" -ge 0 ] || return 1
    date -u -d "@$when" '+%Y-%m-%d %H:%M:%S +0000' || return 1
    return 0
  fi
  # A UTC date, with an optional time; it must name a real moment in the past.
  local date_re='^ *([0-9]{4}-[0-9]{2}-[0-9]{2})([ T]([0-9]{2}:[0-9]{2})(:[0-9]{2})?)? *$'
  if [[ "$raw" =~ $date_re ]]; then
    day=${BASH_REMATCH[1]}
    time=${BASH_REMATCH[3]:-00:00}
    sec=${BASH_REMATCH[4]:-:00}
    normal=$(date -u -d "$day $time$sec" '+%Y-%m-%d %H:%M:%S') || return 1
    [ "$normal" = "$day $time$sec" ] || return 1
    when=$(date -u -d "$normal" +%s) || return 1
    [ "$when" -le "$now" ] || return 1
    echo "$normal +0000"
    return 0
  fi
  return 1
}

# Whether the push of tag $1 at commit $2 is older than the cutoff. The time is that of the workflow
# run that the push started, which GitHub sets: a commit's or a tag's own date is set by whoever
# makes it. If there is no such run, the tag waits.
waited() {
  local tag=$1 commit=$2 pushed
  [ "$when" != now ] || return 0
  pushed=$(gh api -X GET "repos/${DEV_REPO:-}/actions/workflows/$PROVER_WORKFLOW/runs" \
    -f event=push -f branch="$tag" -f per_page=100 \
    --jq "[.workflow_runs[] | select(.head_sha == \"$commit\") | .created_at] | max // empty") \
    || pushed=
  if [ -z "$pushed" ]; then
    echo "::warning::no $PROVER_WORKFLOW run shows when tag $tag was pushed; holding it"
    return 1
  fi
  [ "$(date -u -d "$pushed" +%s)" -le "$(date -u -d "$when" +%s)" ]
}

# Git with the credentials in PUBLIC_URL alone: an empty value clears any header that
# actions/checkout left for github.com.
public_git() { git -c http.https://github.com/.extraheader= "$@"; }

if ! when=$(cutoff "$DELAY") || [ -z "$when" ]; then
  usage="use now, 30m, 6h, 7d, 1w, 1d12h or a past UTC date such as '2026-12-10 12:00'"
  echo "::error::delay '$DELAY_SHOWN' is not understood: $usage"
  exit 1
fi
if [ "$DRY_RUN" != true ] && [ "$ALLOW_EARLY" != true ]; then
  floor=$(date -u -d "-$((MIN_DELAY_DAYS * 86400)) seconds" +%s)
  if [ "$when" = now ] || [ "$(date -u -d "$when" +%s)" -gt "$floor" ]; then
    echo "::error::delay '$DELAY_SHOWN' is under $MIN_DELAY_DAYS days: only an admin can do that"
    exit 1
  fi
fi
if [ -n "$ONLY_TAG" ]; then
  if ! [[ "$ONLY_TAG" =~ $TAG_RE ]] || ! git show-ref --verify --quiet "refs/tags/$ONLY_TAG"; then
    echo "::error::there is no release tag with the name given"
    exit 1
  fi
fi
mode="delay $DELAY_SHOWN"
[ "$when" = now ] || mode="$mode (merged before $when)"
if [ "${GITHUB_EVENT_NAME:-}" = workflow_dispatch ]; then
  mode="$mode, run by ${GITHUB_TRIGGERING_ACTOR:-unknown}"
fi
[ -z "$ONLY_TAG" ] || mode="$mode, only tag $ONLY_TAG"
[ "$DRY_RUN" != true ] || mode="$mode, dry run"
out mode "$mode"

# Everything the public repository has. A failure to read it stops the run here.
public_refs=$(public_git ls-remote --heads --tags "$PUBLIC_URL")
if [ -z "$public_refs" ]; then
  echo "::error::the public repository has no refs; wrong repository?"
  exit 1
fi
declare -A PUB
while read -r sha ref; do PUB["$ref"]=$sha; done <<<"$public_refs"
public_git fetch --quiet --no-tags "$PUBLIC_URL" '+refs/heads/main*:refs/remotes/public/main*'

push=()       # refspecs of branches
tags=()       # refspecs of tags
published=()  # commits that are (or will be) the public tips of the mirrored branches
diverged=()

while read -r branch; do
  [[ "$branch" =~ $BRANCH_RE ]] || continue
  pub=${PUB["refs/heads/$branch"]:-}
  # Checked against the branch's tip, so a public branch with its own commits is always reported.
  if [ -n "$pub" ] && ! git merge-base --is-ancestor "$pub" "origin/$branch"; then
    diverged+=("branch $branch: public $pub is not on it")
    continue
  fi
  if [ "$when" = now ]; then
    sha=$(git rev-parse "origin/$branch")
  else
    sha=$(git rev-list -1 --first-parent --before="$when" "origin/$branch")
  fi
  if [ -z "$sha" ] || { [ -n "$pub" ] && git merge-base --is-ancestor "$sha" "$pub"; }; then
    [ -z "$pub" ] || published+=("$pub")
    continue
  fi
  if [ -n "$pub" ] && ! git merge-base --is-ancestor "$pub" "$sha"; then
    # The public tip came in through a merged side branch; wait until the cutoff passes the merge.
    published+=("$pub")
    continue
  fi
  published+=("$sha")
  push+=("$sha:refs/heads/$branch")
  if [ -n "$pub" ]; then
    commits=$(git rev-list --count --first-parent "$pub..$sha")
    echo "branch $branch: ${pub:0:10}..${sha:0:10} ($commits commits)" >>"$REFS"
  else
    echo "branch $branch: new, at ${sha:0:10}" >>"$REFS"
  fi
done < <(git for-each-ref --format='%(refname:lstrip=3)' refs/remotes/origin)

if [ -n "$ONLY_TAG" ]; then
  push=()
  diverged=()
  : >"$REFS"
fi

# Release tags whose commit is contained in what is public after this run, and PRIVACY-* tags on
# feature branches that have waited.
contained=$RUNNER_TEMP/contained.txt
: >"$contained"
[ ${#published[@]} -eq 0 ] || git rev-list "${published[@]}" | sort >"$contained"
held=0
# Name, object, and the commit an annotated tag points to (the object itself for a plain tag).
tag_format='%(refname:lstrip=2) %(objectname) '
tag_format+='%(if)%(*objectname)%(then)%(*objectname)%(else)%(objectname)%(end)'
while read -r tag object commit; do
  [[ "$tag" =~ $TAG_RE ]] || continue
  [ -z "$ONLY_TAG" ] || [ "$tag" = "$ONLY_TAG" ] || continue
  pub=${PUB["refs/tags/$tag"]:-}
  if [ -n "$pub" ]; then
    [ "$pub" = "$object" ] || diverged+=("tag $tag: public ${pub:0:10}, here ${object:0:10}")
    continue
  fi
  note=
  if ! grep -qxF "$commit" "$contained"; then
    if [[ "$tag" != PRIVACY-* ]] || ! waited "$tag" "$commit"; then
      held=$((held + 1))
      continue
    fi
    note=", from a feature branch"
  fi
  if [ -n "$ONLY_TAG" ] || [ -n "$note" ]; then
    # What the public repository does not have yet, apart from the branches listed above.
    known=()
    [ -n "$ONLY_TAG" ] || known=("${published[@]}")
    commits=$(git rev-list --count "$commit" --not --remotes=public "${known[@]}")
    note="$note, publishes $commits more commits"
  fi
  tags+=("$object:refs/tags/$tag")
  echo "tag $tag: ${commit:0:10}$note" >>"$REFS"
done < <(git for-each-ref --format="$tag_format" refs/tags)

if [ -n "$ONLY_TAG" ] && [ "$held" -gt 0 ]; then
  echo "::error::tag $ONLY_TAG cannot be published: it has not waited for the delay, or it is" \
    "on a feature branch and is not a PRIVACY tag"
  exit 1
fi

# Listed first, since Slack shows only the start of the list.
if [ ${#diverged[@]} -gt 0 ]; then
  { printf 'DIVERGED %s\n' "${diverged[@]}"; cat "$REFS"; } >"$REFS.new"
  mv "$REFS.new" "$REFS"
fi

count=$((${#push[@]} + ${#tags[@]}))
out count "$count"
report "### Mirror to public: $count ref(s) to publish"
report "Mode: $mode"
report "Release tags held back (still waiting, or not PRIVACY and on a feature branch): $held"
{
  echo '```'
  tr '`' "'" <"$REFS"
  echo '```'
} >>"$GITHUB_STEP_SUMMARY"
cat "$REFS"

# No force: the server refuses anything that is not a fast-forward. Branches go first. Tags follow
# three at a time: GitHub starts no workflow for a push of more than three tags, and the public
# repository builds the transaction prover image on a release tag. If a push fails, the next run
# publishes the rest.
args=(--atomic)
[ "$DRY_RUN" != true ] || args+=(--dry-run)
[ ${#push[@]} -eq 0 ] || public_git push "${args[@]}" "$PUBLIC_URL" "${push[@]}"
for ((i = 0; i < ${#tags[@]}; i += 3)); do
  public_git push "${args[@]}" "$PUBLIC_URL" "${tags[@]:i:3}"
done

if [ ${#diverged[@]} -gt 0 ]; then
  for d in "${diverged[@]}"; do
    echo "::error::diverged, not touched: $d"
  done
  out status diverged
  exit 1
fi
if [ "$count" -eq 0 ]; then
  out status up_to_date
elif [ "$DRY_RUN" = true ]; then
  out status dry_run
else
  out status published
fi
