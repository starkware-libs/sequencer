#!/usr/bin/env bash
# Tests publish_images.sh against a throwaway git repository and stand-ins for the registries.
# Needs bash 4+ and jq. Works in new temporary directories, deletes nothing.
set -euo pipefail

SCRIPT="$(cd "$(dirname "$0")" && pwd)/publish_images.sh"
ROOT=$(mktemp -d)
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com
export GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com
export PRIVATE_TOKEN=secret
failed=0
mkdir "$ROOT/bin"

# curl: the tag lists, from $T/private/IMAGE and $T/public/IMAGE ("TAG REVISION[,REVISION]" a line),
# two tags a page. $T/<registry>.code overrides the HTTP status.
cat >"$ROOT/bin/curl" <<'STUB'
#!/usr/bin/env bash
while [ $# -gt 0 ]; do
  case "$1" in -o) body=$2; shift ;; -D) headers=$2; shift ;; https://*) url=$1 ;; esac
  shift
done
case "$url" in */token\?*) echo '{"token":"anonymous"}'; exit 0 ;; esac
case "$url" in https://ghcr.io/*) registry=public ;; *) registry=private ;; esac
image=${url%/tags/list*}
image=${image##*/}
page=1
[[ "$url" != *page=* ]] || page=${url##*page=}
: >"$headers"
if [ -e "$T/$registry.code" ]; then cat "$T/$registry.code"; exit 0; fi
awk -v p="$page" 'int((NR + 1) / 2) == p {print $1}' "$T/$registry/$image" |
  jq -R . | jq -s '{tags: .}' >"$body"
if [ "$(wc -l <"$T/$registry/$image")" -gt $((page * 2)) ]; then
  printf 'Link: </v2/x/%s/tags/list?page=%s>; rel="next"\r\n' "$image" $((page + 1)) >"$headers"
fi
printf 200
STUB

# docker buildx imagetools inspect|create: reads $T/private, appends to $T/public. An image with one
# revision has one platform, as the sequencer's.
cat >"$ROOT/bin/docker" <<'STUB'
#!/usr/bin/env bash
case "$3" in
  inspect)
    image=${4##*/}
    revisions=$(awk -v t="${image#*:}" '$1 == t {print $2}' "$T/private/${image%%:*}")
    jq -n --arg r "$revisions" '
      def image: {config: {Labels: {"org.opencontainers.image.revision": .}}};
      $r | split(",") | if length < 2 then ($r | image)
        else to_entries | map({key: "linux/\(.key)", value: (.value | image)}) | from_entries end'
    ;;
  create)
    if [ "${6##*:}" = "${COPY_FAILS:-}" ]; then exit 1; fi
    image=${6##*/}
    [ "$image" = "${7##*/}" ] || exit 1
    case "$6" in
      ghcr.io/starkware-libs/sequencer/sequencer:*) ;;
      ghcr.io/starkware-libs/sequencer/blockifier-reexecution:*) ;;
      ghcr.io/starkware-libs/starknet-privacy/transaction-prover:*) ;;
      *) exit 1 ;;
    esac
    echo "${image#*:} copied" >>"$T/public/${image%%:*}"
    ;;
esac
STUB
chmod +x "$ROOT/bin/curl" "$ROOT/bin/docker"
export PATH="$ROOT/bin:$PATH"

# setup: a public repository with the tags v1 (annotated), v2 and v3, each on its own commit.
# v1 and v2 have private prover images, and v1 a public one. The other images have none.
setup() {
  T=$(mktemp -d "$ROOT/case.XXXXXX")
  export T
  git init -q -b main "$T/git"
  local v
  for v in v1 v2 v3; do
    git -C "$T/git" commit -q --allow-empty -m "$v"
    if [ "$v" = v1 ]; then git -C "$T/git" tag -a -m x v1; else git -C "$T/git" tag "$v"; fi
  done
  mkdir "$T/private" "$T/public"
  touch "$T"/{private,public}/{sequencer,blockifier-reexecution}
  echo "v1 $(rev v1)" >"$T/private/transaction-prover"
  echo "v2 $(rev v2),$(rev v2)" >>"$T/private/transaction-prover"
  echo "v1 old" >"$T/public/transaction-prover"
}
rev() { git -C "$T/git" rev-parse "$1^{commit}"; }

# run [VAR=VALUE...]: sets rc and status.
run() {
  rc=0
  : >"$T/out"
  env PUBLIC_GIT_URL="$T/git" RUNNER_TEMP="$T" GITHUB_OUTPUT="$T/out" \
    GITHUB_STEP_SUMMARY="$T/summary" "$@" bash "$SCRIPT" >"$T/log" 2>&1 || rc=$?
  status=$(sed -n 's/^status=//p' "$T/out")
}
# public [IMAGE]: the public tags of the image, the prover's by default.
public() { cut -d' ' -f1 "$T/public/${1:-transaction-prover}" | xargs; }

check() {
  if [ "$2" = "$3" ]; then echo "ok: $1"; return; fi
  echo "FAILED: $1: expected '$2', got '$3'"
  sed 's/^/    /' "$T/log"
  failed=1
}

setup
run
check "a public tag's image is published, once" "0 published v1 v2" "$rc $status $(public)"
run
check "nothing is left for the next run" "0 up_to_date v1 v2" "$rc $status $(public)"

setup
run DRY_RUN=true
check "a dry run copies nothing" "0 dry_run v1" "$rc $status $(public)"

setup
echo "PRIVACY-0.14.4-RC.9 $(rev v3)" >>"$T/private/transaction-prover"
echo "$(rev v3)-amd64 $(rev v3)" >>"$T/private/transaction-prover"
run
check "an image whose tag is not public stays private" "0 published v1 v2" "$rc $status $(public)"

setup
: >"$T/public/transaction-prover"
run
check "an annotated tag is compared by its commit" "0 published v1 v2" "$rc $status $(public)"

setup
echo "v3 $(rev v2)" >>"$T/private/transaction-prover"
run
check "an image of another commit is refused, the rest go on" "1  v1 v2" "$rc $status $(public)"

setup
echo "v3 $(rev v3),$(rev v2)" >>"$T/private/transaction-prover"
run
check "so is one with a platform of another commit" "1  v1 v2" "$rc $status $(public)"

setup
echo "v3" >>"$T/private/transaction-prover"
run
check "so is one that names no commit" "1  v1 v2" "$rc $status $(public)"

setup
echo "v3 $(rev v3)" >>"$T/private/transaction-prover"
run COPY_FAILS=v2
check "a failed copy fails the run, the rest go on" "1  v1 v3" "$rc $status $(public)"
run
check "the next run copies it" "0 published v1 v3 v2" "$rc $status $(public)"

setup
{ echo "a x"; echo "b x"; echo "c x"; echo "v3 $(rev v3)"; } >>"$T/private/transaction-prover"
run
check "every page of the tag list is read" "0 published v1 v2 v3" "$rc $status $(public)"

setup
printf 404 >"$T/private.code"
run
check "no private image yet: nothing to do" "0 up_to_date v1" "$rc $status $(public)"

for registry in private public; do
  setup
  printf 403 >"$T/$registry.code"
  run
  check "a $registry registry that refuses the list fails the run" "1  v1" \
    "$rc $status $(public)"
done

setup
run PUBLIC_GIT_URL="$T/none"
check "an unreadable public repository fails the run" "1" "$([ "$rc" -eq 0 ] || echo 1)"
check "and publishes nothing" "v1" "$(public)"

setup
echo "v3 $(rev v3)" >>"$T/private/sequencer"
echo "v2 $(rev v2)" >>"$T/private/blockifier-reexecution"
run
check "every image goes to its own public name" "0 published v3|v2|v1 v2" \
  "$rc $status $(public sequencer)|$(public blockifier-reexecution)|$(public)"

# manual TAGS IMAGES [VAR=VALUE...]: a run by hand.
manual() { run MANUAL=true DEV_GIT_URL="$T/dev" ONLY_TAGS="$1" ONLY_IMAGES="$2" "${@:3}"; }

# Everything can be published: v2 and v3, of the sequencer and the prover. $T/dev, this repository,
# has the public tags and, on one more commit, tags that are not public.
setup_manual() {
  setup
  git clone -q "$T/git" "$T/dev"
  git -C "$T/dev" commit -q --allow-empty -m private
  private=$(git -C "$T/dev" rev-parse HEAD)
  local tag
  for tag in APOLLO-1 PRIVACY-0.14.4-RC.9 PRIVACY-0.14.4-TEST.0; do
    git -C "$T/dev" tag "$tag"
    echo "$tag $private" >>"$T/private/sequencer"
  done
  echo "v3 $(rev v3)" >>"$T/private/transaction-prover"
  { echo "v2 $(rev v2)"; echo "v3 $(rev v3)"; } >>"$T/private/sequencer"
}

setup_manual
manual v3 " transaction-prover "
check "by hand: only the given tag and image" "0 published |v1 v3" \
  "$rc $status $(public sequencer)|$(public)"

setup_manual
manual "v2  v3" "sequencer  transaction-prover"
check "by hand: several tags and images" "0 published v2 v3|v1 v2 v3" \
  "$rc $status $(public sequencer)|$(public)"

setup_manual
manual v2 sequencer DRY_RUN=true
check "by hand: a dry run copies nothing" "0 dry_run " "$rc $status $(public sequencer)"

setup_manual
manual "APOLLO-1 PRIVACY-0.14.4-RC.9 v2" sequencer
check "by hand: a tag that is not public yet" "0 published APOLLO-1 PRIVACY-0.14.4-RC.9 v2|2" \
  "$rc $status $(public sequencer)|$(grep -c 'BEFORE ITS CODE IS PUBLIC' "$T/refs.txt")"

setup_manual
run DEV_GIT_URL="$T/dev"
check "after the mirror, a tag that is not public is left alone" "0 published v2 v3" \
  "$rc $status $(public sequencer)"

# refused WHAT TAGS IMAGES REASON: a run by hand fails with REASON and copies nothing.
refused() {
  manual "$2" "$3"
  check "by hand, nothing is copied if $1" "1  |v1|1" \
    "$rc $status $(public sequencer)|$(public)|$(grep -cF "$4" "$T/log")"
}
setup_manual
refused "a tag does not exist" "v2 v9" "sequencer transaction-prover" \
  "sequencer:v9 cannot be published: the repository does not have this tag"
setup_manual
refused "a tag is internal" "v2 PRIVACY-0.14.4-TEST.0" sequencer "this is not a release tag"
setup_manual
git -C "$T/dev" tag -f v2 >/dev/null
sed -i.bak "s/^v2 .*/v2 $private/" "$T/private/sequencer"
refused "the public tag is on another commit" v2 sequencer \
  "the public repository has this tag on another commit"
setup_manual
refused "an image is already public" "v1 v2" transaction-prover "it is already public"
setup_manual
refused "an image is not in the private registry" v2 "sequencer blockifier-reexecution" \
  "blockifier-reexecution:v2 cannot be published: the private registry does not have it"
setup_manual
echo "v1 $(rev v2)" >>"$T/private/sequencer"
refused "an image is of another commit" "v1 v2" sequencer "it was built from"
setup_manual
refused "no tag is given" " " sequencer "choose at least one tag and one image"
setup_manual
refused "no image is chosen" v2 "  " "choose at least one tag and one image"
setup_manual
refused "a tag is a pattern" "*" sequencer "sequencer:* cannot be published: this is not a release"

exit "$failed"
