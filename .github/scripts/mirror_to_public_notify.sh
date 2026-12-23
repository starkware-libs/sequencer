#!/usr/bin/env bash
# Posts the outcome of .github/scripts/mirror_to_public.sh to a Slack channel. A failure to post is
# a warning: it never fails the run that published.
#
# Environment: SLACK_BOT_TOKEN (a bot with chat:write, invited to the channel), SLACK_CHANNEL
# (the channel's ID), STATUS, MODE and COUNT (mirror_to_public.sh's outputs), PUBLIC_REPO
# (owner/name), RUN_URL, and RUNNER_TEMP, where mirror_to_public.sh left refs.txt.
set -uo pipefail

if [ -z "${SLACK_BOT_TOKEN:-}" ] || [ -z "${SLACK_CHANNEL:-}" ]; then
  echo "::warning::SLACK_BOT_TOKEN or the MIRROR_SLACK_CHANNEL variable is not set; not posting"
  exit 0
fi

count="${COUNT:-0}"
case "${STATUS:-}" in
  published) title=":white_check_mark: Published $count ref(s) to $PUBLIC_REPO" ;;
  dry_run) title=":mag: Dry run: would publish $count ref(s) to $PUBLIC_REPO" ;;
  up_to_date) title=":information_source: $PUBLIC_REPO is up to date" ;;
  diverged) title=":x: $PUBLIC_REPO has diverged; the refs marked DIVERGED were not touched" ;;
  *) title=":x: Publishing to $PUBLIC_REPO failed" ;;
esac

list=""
commits="$RUNNER_TEMP/refs.txt"
if [ -s "$commits" ]; then
  # A backtick in a ref name would end the code block early.
  list=$(head -n 20 "$commits" | tr '`' "'")
  total=$(wc -l <"$commits" | tr -d ' ')
  if [ "$total" -gt 20 ]; then
    list="$list"$'\n'"…and $((total - 20)) more"
  fi
  list=$'\n```\n'"$list"$'\n```'
fi

text="*$title*"$'\n'"Mode: ${MODE:-none}"$'\n'"<$RUN_URL|Run log>$list"

payload=$(jq -n --arg channel "$SLACK_CHANNEL" --arg text "$text" \
  '{channel: $channel, text: $text, unfurl_links: false, unfurl_media: false}')
response=$(curl -sS -X POST https://slack.com/api/chat.postMessage \
  -H "Authorization: Bearer $SLACK_BOT_TOKEN" \
  -H "Content-Type: application/json; charset=utf-8" \
  --data "$payload")
if ! jq -e '.ok' >/dev/null <<<"$response"; then
  echo "::warning::Slack did not take the message: $(jq -r '.error // .' <<<"$response")"
fi
exit 0
