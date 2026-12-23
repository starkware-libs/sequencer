#!/usr/bin/env bash
# Copies the images of release tags from the private registry to the public one. An image is copied
# only if it was built from its tag's commit, and never replaces a public image.
# Run by .github/workflows/publish_images.yml. Tested by publish_images_test.sh.
#
# After the mirror (MANUAL=false) it copies every image whose tag is in the public repository; one
# that fails does not stop the rest. By hand (MANUAL=true) it copies ONLY_IMAGES at ONLY_TAGS,
# release tags of this repository that need not be public yet, and nothing at all if any of them
# cannot be published. The workflow has another person approve such a run.
#
# Environment:
#   PRIVATE_TOKEN   an access token that can list the private images' tags; docker is logged in to
#                   both registries
#   PUBLIC_GIT_URL  the public repository, read without credentials
#   DEV_GIT_URL     this repository, with credentials; only read by hand
#   DRY_RUN         true: report what would be published, copy nothing
#   MANUAL, ONLY_TAGS, ONLY_IMAGES  see above; the lists are separated by spaces
#
# Writes status (published, dry_run or up_to_date) and count to GITHUB_OUTPUT, the images to
# $RUNNER_TEMP/refs.txt, and a report to GITHUB_STEP_SUMMARY.
set -euo pipefail

: "${PRIVATE_TOKEN:?}" "${PUBLIC_GIT_URL:?}"
: "${GITHUB_OUTPUT:?}" "${GITHUB_STEP_SUMMARY:?}" "${RUNNER_TEMP:?}"
DRY_RUN="${DRY_RUN:-false}"
MANUAL="${MANUAL:-false}"
PRIVATE_REGISTRY=us-central1-docker.pkg.dev/starkware-private-registry/sequencer
declare -A PUBLIC_IMAGE=(
  [sequencer]=ghcr.io/starkware-libs/sequencer/sequencer
  [blockifier-reexecution]=ghcr.io/starkware-libs/sequencer/blockifier-reexecution
  [transaction-prover]=ghcr.io/starkware-libs/starknet-privacy/transaction-prover
)
REVISION=org.opencontainers.image.revision
# The release tags that mirror_to_public.sh publishes.
TAG_RE='^(v[0-9]|APOLLO-|PRIVACY-[0-9]+\.[0-9]+\.[0-9]+-RC\.[0-9]+$)'
REFS="$RUNNER_TEMP/refs.txt"
: >"$REFS"

# list_tags IMAGE CURL_AUTH...: the image's tags, one a line. None if the image does not exist yet.
# Any other failure stops the run: a list that is cut short must not look complete.
list_tags() {
  local host=${1%%/*} name=${1#*/} url code
  local body="$RUNNER_TEMP/tags.json" headers="$RUNNER_TEMP/tags.headers"
  shift
  url="https://$host/v2/$name/tags/list?n=1000"
  while [ -n "$url" ]; do
    code=$(curl -sS --retry 3 -o "$body" -D "$headers" -w '%{http_code}' "$@" "$url") || return 1
    [ "$code" != 404 ] || return 0
    if [ "$code" != 200 ]; then
      echo "::error::listing the tags of $host/$name failed with HTTP $code" >&2
      return 1
    fi
    jq -r '.tags // [] | .[]' "$body" || return 1
    # The next page, as a path or a full URL: `link: </v2/...>; rel="next"`.
    url=$(tr -d '\r' <"$headers" | sed -nE 's/^link: *<([^>]+)>.*rel="?next"?.*/\1/Ip')
    case "$url" in /*) url="https://$host$url" ;; esac
  done
}

# load_tags ARRAY GIT_URL: sets ARRAY[tag] to the commit of each tag of the repository.
load_tags() {
  local -n commits=$1
  local tags sha ref tag
  tags=$(git ls-remote --tags "$2") || return 1
  if [ -z "$tags" ]; then
    echo "::error::the repository for $1 has no tags; wrong repository?"
    return 1
  fi
  # An annotated tag is listed twice, the second time as `tag^{}` with its commit.
  while read -r sha ref; do
    tag=${ref#refs/tags/}
    # shellcheck disable=SC2034 # Sets the caller's array.
    commits["${tag%^\{\}}"]=$sha
  done <<<"$tags"
}

# problem IMAGE TAG: why this image cannot be published; nothing if it can.
problem() {
  local commit public=${PUBLIC_COMMIT["$2"]:-} built_from
  commit=$(commit_of "$2")
  if ! [[ "$2" =~ $TAG_RE ]]; then
    echo "this is not a release tag"
  elif [ -z "$commit" ]; then
    echo "the repository does not have this tag"
  elif [ -n "$public" ] && [ "$public" != "$commit" ]; then
    echo "the public repository has this tag on another commit, $public"
  elif [ -n "${PUBLISHED["$1:$2"]:-}" ]; then
    echo "it is already public"
  elif [ -z "${PRIVATE["$1:$2"]:-}" ]; then
    echo "the private registry does not have it"
  # The commits that the image's platforms were built from: exactly one, the tag's.
  elif ! built_from=$(docker buildx imagetools inspect "$PRIVATE_REGISTRY/$1:$2" \
    --format '{{json .Image}}' </dev/null |
    jq -r --arg key "$REVISION" \
      'if has("config") then [.] else [.[]] end | map(.config.Labels[$key]) | unique | join(" ")')
  then
    echo "the private image cannot be read"
  elif [ "$built_from" != "$commit" ]; then
    echo "it was built from '$built_from', and the tag is $commit"
  fi
}

if [ "$MANUAL" = true ]; then
  # On any whitespace, without expanding a `*`.
  read -r -d '' -a only_tags <<<"${ONLY_TAGS:-}" || true
  read -r -d '' -a images <<<"${ONLY_IMAGES:-}" || true
  if [ ${#only_tags[@]} -eq 0 ] || [ ${#images[@]} -eq 0 ]; then
    echo "::error::choose at least one tag and one image"
    exit 1
  fi
else
  images=(sequencer blockifier-reexecution transaction-prover)
fi

declare -A PUBLIC_COMMIT DEV_COMMIT PRIVATE PUBLISHED
load_tags PUBLIC_COMMIT "$PUBLIC_GIT_URL"
if [ "$MANUAL" = true ]; then load_tags DEV_COMMIT "${DEV_GIT_URL:?}"; fi

# commit_of TAG: the commit that the tag's images must be built from.
commit_of() {
  if [ "$MANUAL" = true ]; then
    echo "${DEV_COMMIT["$1"]:-}"
  else
    echo "${PUBLIC_COMMIT["$1"]:-}"
  fi
}

candidates=() # IMAGE:TAG
for image in "${images[@]}"; do
  public_image=${PUBLIC_IMAGE["$image"]}
  private_tags=$(list_tags "$PRIVATE_REGISTRY/$image" -u "oauth2accesstoken:$PRIVATE_TOKEN")
  # Anonymous, as anyone who pulls the image.
  anonymous=$(curl -sSf --retry 3 \
    "https://${public_image%%/*}/token?scope=repository:${public_image#*/}:pull" | jq -er .token)
  public_tags=$(list_tags "$public_image" -H "Authorization: Bearer $anonymous")
  while read -r tag; do PUBLISHED["$image:$tag"]=1; done <<<"$public_tags"
  while read -r tag; do
    PRIVATE["$image:$tag"]=1
    # Not a public release tag, or done: nothing to do after the mirror.
    if [ "$MANUAL" = true ] || [ -z "$tag" ] || [ -z "${PUBLIC_COMMIT["$tag"]:-}" ] ||
      [ -n "${PUBLISHED["$image:$tag"]:-}" ]; then continue; fi
    candidates+=("$image:$tag")
  done <<<"$private_tags"
  if [ "$MANUAL" = true ]; then candidates+=("${only_tags[@]/#/$image:}"); fi
done

failed=0
ready=()
for candidate in "${candidates[@]}"; do
  why=$(problem "${candidate%%:*}" "${candidate#*:}")
  if [ -n "$why" ]; then
    echo "::error::$candidate cannot be published: $why"
    failed=1
  else
    ready+=("$candidate")
  fi
done
if [ "$MANUAL" = true ] && [ "$failed" -ne 0 ]; then
  echo "::error::nothing was copied"
  exit 1
fi

count=0
for candidate in "${ready[@]}"; do
  image=${candidate%%:*}
  tag=${candidate#*:}
  if [ "$DRY_RUN" != true ]; then
    # --prefer-index=false copies the manifest as it is, with the same digest.
    if ! docker buildx imagetools create --prefer-index=false \
      -t "${PUBLIC_IMAGE["$image"]}:$tag" "$PRIVATE_REGISTRY/$candidate" </dev/null; then
      echo "::error::copying $candidate failed"
      failed=1
      continue
    fi
  fi
  count=$((count + 1))
  commit=$(commit_of "$tag")
  note=
  [ -n "${PUBLIC_COMMIT["$tag"]:-}" ] || note=", BEFORE ITS CODE IS PUBLIC"
  echo "$image $tag: built from ${commit:0:10}$note" >>"$REFS"
done

echo "count=$count" >>"$GITHUB_OUTPUT"
{
  echo "### Publish images: $count image(s)"
  [ "$DRY_RUN" != true ] || echo "Dry run: nothing was copied."
  echo '```'
  cat "$REFS"
  echo '```'
} | tee -a "$GITHUB_STEP_SUMMARY"

[ "$failed" -eq 0 ] || exit 1
if [ "$count" -eq 0 ]; then
  status=up_to_date
elif [ "$DRY_RUN" = true ]; then
  status=dry_run
else
  status=published
fi
echo "status=$status" >>"$GITHUB_OUTPUT"
