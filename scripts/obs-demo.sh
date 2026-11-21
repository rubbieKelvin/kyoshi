#!/usr/bin/env bash
# Feeds a realistic stretch of fake chat and to-do activity to a running kyoshid, for checking the
# overlays in OBS (milestone 1.11) without a live stream. Usage: scripts/obs-demo.sh [seconds-between-steps]
set -euo pipefail

cd "$(dirname "$0")/.."
K="${KYOSHID:-target/debug/kyoshid}"
D="${1:-2}"
ctl() { "$K" ctl "$@"; }
step() { echo "-> $*"; sleep "$D"; }

echo "Seeding the to-do list"
for t in "Plan the stream" "Build the overlay" "Wire up chat commands" "Test in OBS" "Celebrate"; do ctl todo add "$t"; done
step "to-do ready"

ctl say Ada member "hey everyone!";               step "member chat"
ctl say Grace moderator "welcome in, be nice";    step "moderator chat"
ctl say Linus everyone "what are you building?";  step "viewer chat"
ctl say Linus everyone "!help";                   step "command hidden from chat; help is logged by the daemon"
ctl member Newbie Gold;                           step "new member announcement"
ctl superchat Rich 20 5 "keep up the great work"; step "Super Chat tier 5"
ctl superchat Small 2 1;                          step "Super Chat tier 1, no comment"
ctl milestone Loyal 6 "six months already";       step "member milestone"
ctl gift Generous 5;                              step "membership gift"
ctl say Streamer owner "thanks all!";             step "owner chat"
ctl say Spammer everyone "buy my scam now";       step "visible until the filter is set"
ctl filter scam;                                  step "filter set (the next scam message is hidden)"
ctl say Spammer2 everyone "another scam link";    step "hidden by the word filter"

ctl say Viewer everyone "!task";                  step "!task pulses the active task"
ctl say Viewer2 everyone "!todo";                 step "!todo expands the list for 10 s"
sleep 8
ctl say Streamer owner "!todo done";              step "tick and promote the next task"
ctl say Streamer owner "!todo add Review the recording"; step "owner added a task"
ctl say Viewer3 everyone "!todo add hax";         step "not the owner: ignored"
ctl todo list
echo "Done."
